//! HTTP client for Loki, either directly or through the Grafana datasource proxy.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::store::{AuthKind, ConnectionKind, Profile};

/// Loki's default `max_entries_limit_per_query`.
const PAGE_SIZE: usize = 5000;

pub type Labels = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Backward,
    Forward,
}

impl Direction {
    fn as_str(self) -> &'static str {
        match self {
            Direction::Backward => "backward",
            Direction::Forward => "forward",
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct LogEntry {
    /// Timestamp in nanoseconds since epoch, as a string (exceeds JS number precision).
    pub t: String,
    /// Index into `LogQueryResult::streams`.
    pub s: usize,
    /// Log line.
    pub l: String,
}

#[derive(Debug, Serialize)]
pub struct LogQueryResult {
    pub streams: Vec<Labels>,
    pub entries: Vec<LogEntry>,
    /// True when the limit was reached and more entries may exist in the range.
    pub truncated: bool,
}

#[derive(Debug, Serialize)]
pub struct Datasource {
    pub uid: String,
    pub name: String,
}

#[derive(Clone)]
pub struct LokiClient {
    http: reqwest::Client,
    /// URL prefix to which `/loki/api/v1/...` paths are appended.
    base: String,
    auth: Auth,
    tenant_id: Option<String>,
    page_size: usize,
}

#[derive(Clone)]
enum Auth {
    None,
    Basic { username: String, password: String },
    Bearer(String),
}

impl LokiClient {
    pub fn new(http: reqwest::Client, profile: &Profile, secret: Option<String>) -> Result<Self> {
        let url = profile.url.trim_end_matches('/');
        let base = match profile.kind {
            ConnectionKind::Direct => url.to_string(),
            ConnectionKind::Grafana => {
                let uid = profile
                    .datasource_uid
                    .as_deref()
                    .filter(|u| !u.is_empty())
                    .ok_or(Error::NoDatasource)?;
                format!("{url}/api/datasources/proxy/uid/{uid}")
            }
        };
        Ok(Self {
            http,
            base,
            auth: make_auth(profile.auth, profile.username.clone(), secret),
            tenant_id: profile.tenant_id.clone().filter(|t| !t.is_empty()),
            page_size: PAGE_SIZE,
        })
    }

    async fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value> {
        let req = self.http.get(format!("{}{}", self.base, path)).query(query);
        let req = apply_auth(req, &self.auth);
        let req = match &self.tenant_id {
            Some(t) => req.header("X-Scope-OrgID", t),
            None => req,
        };
        send_json(req).await
    }

    pub async fn labels(&self, start_ns: i128, end_ns: i128) -> Result<Vec<String>> {
        let v = self
            .get("/loki/api/v1/labels", &[("start", start_ns.to_string()), ("end", end_ns.to_string())])
            .await?;
        string_list(&v)
    }

    pub async fn label_values(
        &self,
        name: &str,
        selector: Option<&str>,
        start_ns: i128,
        end_ns: i128,
    ) -> Result<Vec<String>> {
        let mut q = vec![("start", start_ns.to_string()), ("end", end_ns.to_string())];
        if let Some(sel) = selector.filter(|s| !s.is_empty()) {
            q.push(("query", sel.to_string()));
        }
        let path = format!("/loki/api/v1/label/{}/values", urlencode_segment(name));
        let v = self.get(&path, &q).await?;
        string_list(&v)
    }

    /// Runs a log query, paging through Loki's per-request limit until `limit` entries are collected.
    pub async fn query_logs(
        &self,
        query: &str,
        start_ns: i128,
        end_ns: i128,
        limit: usize,
        direction: Direction,
    ) -> Result<LogQueryResult> {
        let mut streams: Vec<Labels> = Vec::new();
        let mut stream_index: HashMap<Labels, usize> = HashMap::new();
        let mut entries: Vec<(i128, LogEntry)> = Vec::new();
        let mut seen: HashSet<(i128, usize, u64)> = HashSet::new();
        let (mut start, mut end) = (start_ns, end_ns);
        // One extra entry tells us whether the range holds more than `limit`.
        let page_limit = (limit + 1).min(self.page_size);

        loop {
            let v = self
                .get(
                    "/loki/api/v1/query_range",
                    &[
                        ("query", query.to_string()),
                        ("start", start.to_string()),
                        ("end", end.to_string()),
                        ("limit", page_limit.to_string()),
                        ("direction", direction.as_str().to_string()),
                    ],
                )
                .await?;
            let page = parse_streams(&v)?;

            let page_len = page.len();
            let mut added = 0;
            let (mut min_ts, mut max_ts) = (i128::MAX, i128::MIN);
            for (labels, ts, line) in page {
                min_ts = min_ts.min(ts);
                max_ts = max_ts.max(ts);
                let idx = *stream_index.entry(labels.clone()).or_insert_with(|| {
                    streams.push(labels);
                    streams.len() - 1
                });
                if seen.insert((ts, idx, hash_str(&line))) {
                    entries.push((ts, LogEntry { t: ts.to_string(), s: idx, l: line }));
                    added += 1;
                }
            }

            if page_len < page_limit || added == 0 || entries.len() > limit {
                break;
            }
            // Overlap the boundary timestamp by one ns; duplicates are filtered by `seen`.
            match direction {
                Direction::Backward => end = min_ts + 1,
                Direction::Forward => start = max_ts,
            }
        }

        match direction {
            Direction::Backward => entries.sort_by_key(|e| std::cmp::Reverse(e.0)),
            Direction::Forward => entries.sort_by_key(|e| e.0),
        }
        let truncated = entries.len() > limit;
        entries.truncate(limit);
        Ok(LogQueryResult { streams, entries: entries.into_iter().map(|(_, e)| e).collect(), truncated })
    }

    /// Number of log lines per `step_s` bucket, as `(unix seconds, count)` pairs.
    pub async fn volume(&self, query: &str, start_ns: i128, end_ns: i128, step_s: u64) -> Result<Vec<(f64, f64)>> {
        let metric = format!("sum(count_over_time({query} [{step_s}s]))");
        let v = self
            .get(
                "/loki/api/v1/query_range",
                &[
                    ("query", metric),
                    ("start", start_ns.to_string()),
                    ("end", end_ns.to_string()),
                    ("step", format!("{step_s}s")),
                ],
            )
            .await?;
        let mut points = Vec::new();
        for series in v["data"]["result"].as_array().into_iter().flatten() {
            for p in series["values"].as_array().into_iter().flatten() {
                let ts = p[0].as_f64().unwrap_or_default();
                let n = p[1].as_str().and_then(|s| s.parse().ok()).unwrap_or_default();
                points.push((ts, n));
            }
        }
        Ok(points)
    }
}

/// Lists Loki datasources configured in a Grafana instance.
pub async fn grafana_datasources(
    http: &reqwest::Client,
    url: &str,
    auth: AuthKind,
    username: Option<String>,
    secret: Option<String>,
) -> Result<Vec<Datasource>> {
    let req = http.get(format!("{}/api/datasources", url.trim_end_matches('/')));
    let v = send_json(apply_auth(req, &make_auth(auth, username, secret))).await?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["type"] == "loki")
        .map(|d| Datasource {
            uid: d["uid"].as_str().unwrap_or_default().to_string(),
            name: d["name"].as_str().unwrap_or_default().to_string(),
        })
        .collect())
}

fn make_auth(kind: AuthKind, username: Option<String>, secret: Option<String>) -> Auth {
    match kind {
        AuthKind::None => Auth::None,
        AuthKind::Basic => Auth::Basic { username: username.unwrap_or_default(), password: secret.unwrap_or_default() },
        AuthKind::Bearer => Auth::Bearer(secret.unwrap_or_default()),
    }
}

fn apply_auth(req: reqwest::RequestBuilder, auth: &Auth) -> reqwest::RequestBuilder {
    match auth {
        Auth::None => req,
        Auth::Basic { username, password } => req.basic_auth(username, Some(password)),
        Auth::Bearer(token) => req.bearer_auth(token),
    }
}

async fn send_json(req: reqwest::RequestBuilder) -> Result<Value> {
    let resp = req.send().await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        let mut body = body.trim().to_string();
        if body.len() > 500 {
            body.truncate(body.floor_char_boundary(500));
            body.push('…');
        }
        return Err(Error::Api { status: status.as_u16(), body });
    }
    Ok(serde_json::from_str(&body)?)
}

fn string_list(v: &Value) -> Result<Vec<String>> {
    let mut list: Vec<String> = v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(str::to_string))
        .collect();
    list.sort();
    Ok(list)
}

fn parse_streams(v: &Value) -> Result<Vec<(Labels, i128, String)>> {
    let data = &v["data"];
    match data["resultType"].as_str() {
        Some("streams") => {}
        Some(other) => {
            return Err(Error::MetricQuery(other.to_string()));
        }
        None => return Err(Error::UnexpectedResponse),
    }
    let mut out = Vec::new();
    for stream in data["result"].as_array().into_iter().flatten() {
        let labels: Labels = serde_json::from_value(stream["stream"].clone()).unwrap_or_default();
        for value in stream["values"].as_array().into_iter().flatten() {
            let ts = value[0].as_str().and_then(|s| s.parse::<i128>().ok());
            let line = value[1].as_str();
            if let (Some(ts), Some(line)) = (ts, line) {
                out.push((labels.clone(), ts, line.to_string()));
            }
        }
    }
    Ok(out)
}

fn hash_str(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn urlencode_segment(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    fn profile(url: &str) -> Profile {
        Profile {
            id: Some(1),
            name: "test".into(),
            kind: ConnectionKind::Direct,
            url: url.into(),
            datasource_uid: None,
            auth: AuthKind::None,
            username: None,
            tenant_id: Some("tenant-a".into()),
            tls_insecure: false,
        }
    }

    fn streams_body(values: &[(i128, &str)]) -> Value {
        serde_json::json!({
            "status": "success",
            "data": {
                "resultType": "streams",
                "result": [{
                    "stream": {"app": "api"},
                    "values": values.iter().map(|(t, l)| [t.to_string(), l.to_string()]).collect::<Vec<_>>()
                }]
            }
        })
    }

    /// Serves 12 entries at ts 1..=12, honoring `end` (exclusive), `limit` and backward direction.
    struct FakeLoki;
    impl wiremock::Respond for FakeLoki {
        fn respond(&self, req: &Request) -> ResponseTemplate {
            let q: HashMap<String, String> = req.url.query_pairs().into_owned().collect();
            let end: i128 = q["end"].parse().unwrap();
            let limit: usize = q["limit"].parse().unwrap();
            let values: Vec<(i128, &str)> =
                (1..=12).rev().filter(|t| *t < end).take(limit).map(|t| (t, "line")).collect();
            ResponseTemplate::new(200).set_body_json(streams_body(&values))
        }
    }

    #[tokio::test]
    async fn paginates_backward_and_dedupes() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/loki/api/v1/query_range"))
            .and(wiremock::matchers::header("X-Scope-OrgID", "tenant-a"))
            .respond_with(FakeLoki)
            .mount(&server)
            .await;

        let mut client = LokiClient::new(reqwest::Client::new(), &profile(&server.uri()), None).unwrap();
        client.page_size = 5;
        let all = client.query_logs("{app=\"api\"}", 0, 100, 12, Direction::Backward).await.unwrap();
        assert_eq!(all.entries.len(), 12);
        assert!(!all.truncated);
        assert_eq!(all.entries[0].t, "12");
        assert_eq!(all.streams.len(), 1);

        let partial = client.query_logs("{app=\"api\"}", 0, 100, 5, Direction::Backward).await.unwrap();
        assert_eq!(partial.entries.iter().map(|e| e.t.as_str()).collect::<Vec<_>>(), ["12", "11", "10", "9", "8"]);
        assert!(partial.truncated);
    }

    #[tokio::test]
    async fn rejects_metric_queries_and_reports_api_errors() {
        let server = MockServer::start().await;
        Mock::given(path("/loki/api/v1/query_range"))
            .and(query_param("query", "rate({a=\"b\"}[1m])"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "status": "success", "data": {"resultType": "matrix", "result": []}
            })))
            .mount(&server)
            .await;
        Mock::given(path("/loki/api/v1/query_range"))
            .and(query_param("query", "{bad"))
            .respond_with(ResponseTemplate::new(400).set_body_string("parse error at line 1"))
            .mount(&server)
            .await;

        let client = LokiClient::new(reqwest::Client::new(), &profile(&server.uri()), None).unwrap();
        let err = client.query_logs("rate({a=\"b\"}[1m])", 0, 10, 10, Direction::Backward).await.unwrap_err();
        assert!(err.to_string().contains("matrix"));
        let err = client.query_logs("{bad", 0, 10, 10, Direction::Backward).await.unwrap_err();
        assert!(matches!(err, Error::Api { status: 400, .. }));
    }

    #[tokio::test]
    async fn grafana_profile_uses_datasource_proxy() {
        let server = MockServer::start().await;
        Mock::given(path("/api/datasources/proxy/uid/abc/loki/api/v1/labels"))
            .and(wiremock::matchers::header("authorization", "Bearer tok"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "status": "success", "data": ["job", "app"]
            })))
            .mount(&server)
            .await;
        let mut p = profile(&format!("{}/", server.uri()));
        p.kind = ConnectionKind::Grafana;
        p.datasource_uid = Some("abc".into());
        p.auth = AuthKind::Bearer;
        p.tenant_id = None;
        let client = LokiClient::new(reqwest::Client::new(), &p, Some("tok".into())).unwrap();
        assert_eq!(client.labels(0, 1).await.unwrap(), ["app", "job"]);
    }

    /// Runs against the local stack: `docker compose -f dev/docker-compose.yml up -d`, then `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore = "requires dev/docker-compose.yml"]
    async fn against_dev_stack() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as i128;
        let two_hours = 2 * 3600 * 1_000_000_000i128;

        let direct = LokiClient::new(reqwest::Client::new(), &profile("http://localhost:3100"), None).unwrap();
        let mut grafana_profile = profile("http://localhost:3000");
        grafana_profile.kind = ConnectionKind::Grafana;
        grafana_profile.datasource_uid = Some("loki".into());
        grafana_profile.auth = AuthKind::Basic;
        grafana_profile.username = Some("admin".into());
        grafana_profile.tenant_id = None;
        let grafana = LokiClient::new(reqwest::Client::new(), &grafana_profile, Some("admin".into())).unwrap();

        for client in [&direct, &grafana] {
            assert!(client.labels(now - two_hours, now).await.unwrap().contains(&"app".to_string()));
            let apps = client.label_values("app", None, now - two_hours, now).await.unwrap();
            assert_eq!(apps, ["api", "nginx", "worker"]);

            // More than one page (PAGE_SIZE = 5000).
            let r = client.query_logs("{namespace=\"shop\"}", now - two_hours, now, 7000, Direction::Backward).await.unwrap();
            assert_eq!(r.entries.len(), 7000);
            assert!(r.truncated);
            let ts: Vec<i128> = r.entries.iter().map(|e| e.t.parse().unwrap()).collect();
            assert!(ts.windows(2).all(|w| w[0] >= w[1]), "entries sorted newest first");

            let errors = client
                .query_logs("{app=\"api\"} | json | level=\"error\"", now - two_hours, now, 100, Direction::Forward)
                .await
                .unwrap();
            assert!(!errors.entries.is_empty());
            assert!(errors.entries.iter().all(|e| e.l.contains("\"error\"")));

            let volume = client.volume("{app=\"api\"} | json", now - two_hours, now, 300).await.unwrap();
            assert!(volume.iter().map(|p| p.1).sum::<f64>() > 0.0);
        }

        let ds = grafana_datasources(&reqwest::Client::new(), "http://localhost:3000", AuthKind::Basic, Some("admin".into()), Some("admin".into()))
            .await
            .unwrap();
        assert_eq!(ds.iter().map(|d| d.uid.as_str()).collect::<Vec<_>>(), ["loki"]);
    }
}
