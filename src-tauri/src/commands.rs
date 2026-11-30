use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, State};

use crate::error::{Error, Result};
use crate::loki::{self, Datasource, Direction, LogQueryResult, LokiClient};
use crate::menu::MenuLabels;
use crate::secrets::{self, Secret};
use crate::store::{AuthKind, HistoryItem, Profile, SavedQuery, Store};

/// Largest result the UI offers (`LIMITS` in `+page.svelte`); also enforced here.
const MAX_LIMIT: usize = 100_000;

pub struct AppState {
    pub store: Mutex<Store>,
    /// Client trusting the system roots only.
    http: reqwest::Client,
    /// Client that doesn't verify certificates (profiles with "don't verify TLS").
    http_insecure: reqwest::Client,
    /// Clients that also trust a profile's CA certificate, keyed by its PEM.
    http_with_ca: Mutex<HashMap<String, reqwest::Client>>,
    /// Secrets read from the OS keychain, cached to avoid repeated keychain prompts. Zeroed when dropped.
    secrets: Mutex<HashMap<i64, Option<Secret>>>,
}

fn http_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(concat!("lokilog/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        // Time without receiving any data; slow queries are fine as long as the server responds.
        .read_timeout(Duration::from_secs(300))
        .redirect(loki::redirect_policy())
}

/// Treats an empty or whitespace-only CA field as "no custom CA".
fn normalize_ca(ca_cert: Option<String>) -> Option<String> {
    ca_cert.map(|c| c.trim().to_string()).filter(|c| !c.is_empty())
}

impl AppState {
    pub fn new(store: Store) -> Result<Self> {
        Ok(Self {
            store: Mutex::new(store),
            http: http_builder().build()?,
            http_insecure: http_builder().tls_danger_accept_invalid_certs(true).build()?,
            http_with_ca: Mutex::new(HashMap::new()),
            secrets: Mutex::new(HashMap::new()),
        })
    }

    /// HTTP client for a profile: certificates are verified against the system roots plus
    /// `ca_cert` when given, unless `tls_insecure` turns verification off (the CA is then irrelevant).
    fn http(&self, tls_insecure: bool, ca_cert: Option<&str>) -> Result<reqwest::Client> {
        if tls_insecure {
            return Ok(self.http_insecure.clone());
        }
        let Some(pem) = ca_cert.filter(|c| !c.trim().is_empty()) else {
            return Ok(self.http.clone());
        };
        if let Some(client) = self.http_with_ca.lock().unwrap().get(pem) {
            return Ok(client.clone());
        }
        let client = http_builder().tls_certs_merge(loki::parse_ca_cert(pem)?).build()?;
        self.http_with_ca.lock().unwrap().insert(pem.to_string(), client.clone());
        Ok(client)
    }

    fn secret(&self, profile_id: i64) -> Result<Option<Secret>> {
        if let Some(s) = self.secrets.lock().unwrap().get(&profile_id) {
            return Ok(s.clone());
        }
        let s = secrets::get(profile_id)?;
        self.secrets.lock().unwrap().insert(profile_id, s.clone());
        Ok(s)
    }

    fn client(&self, profile_id: i64) -> Result<LokiClient> {
        let profile = self.store.lock().unwrap().profile(profile_id)?;
        LokiClient::new(self.http(profile.tls_insecure, profile.ca_cert.as_deref())?, &profile, self.secret(profile_id)?)
    }
}

fn ms_to_ns(ms: i64) -> i128 {
    ms as i128 * 1_000_000
}

#[tauri::command]
pub fn list_profiles(state: State<AppState>) -> Result<Vec<Profile>> {
    state.store.lock().unwrap().profiles()
}

/// Saves a profile. `secret`: `None` keeps the stored secret, `Some("")` removes it.
///
/// A stored secret is bound to the origin it was saved for: pointing the profile at another
/// server requires entering the secret again, so it can't be redirected to a different host.
#[tauri::command]
pub fn save_profile(state: State<AppState>, mut profile: Profile, secret: Option<String>) -> Result<i64> {
    let secret = secret.map(Secret::new);
    loki::parse_base_url(&profile.url)?;
    profile.url = profile.url.trim().to_string();
    profile.ca_cert = normalize_ca(profile.ca_cert);
    if let Some(pem) = &profile.ca_cert {
        loki::parse_ca_cert(pem)?;
    }
    if let (Some(id), None) = (profile.id, &secret)
        && profile.auth != AuthKind::None
    {
        let stored_url = state.store.lock().unwrap().profile(id)?.url;
        if !loki::same_origin(&stored_url, &profile.url) && state.secret(id)?.is_some() {
            return Err(Error::SecretReentry);
        }
    }
    let id = state.store.lock().unwrap().save_profile(&profile)?;
    if profile.auth == AuthKind::None {
        secrets::delete(id)?;
        state.secrets.lock().unwrap().insert(id, None);
    } else if let Some(secret) = secret {
        if secret.is_empty() { secrets::delete(id)? } else { secrets::set(id, &secret)? }
        state.secrets.lock().unwrap().insert(id, Some(secret).filter(|s| !s.is_empty()));
    }
    Ok(id)
}

#[tauri::command]
pub fn delete_profile(state: State<AppState>, id: i64) -> Result<()> {
    state.store.lock().unwrap().delete_profile(id)?;
    state.secrets.lock().unwrap().remove(&id);
    secrets::delete(id)
}

/// Lists Loki datasources in Grafana. Falls back to the stored secret of `profile_id` when `secret` is not given,
/// but only for the origin that profile was saved with.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // each argument is a named field of the JS call
pub async fn grafana_datasources(
    state: State<'_, AppState>,
    url: String,
    auth: AuthKind,
    username: Option<String>,
    secret: Option<String>,
    tls_insecure: bool,
    ca_cert: Option<String>,
    profile_id: Option<i64>,
) -> Result<Vec<Datasource>> {
    let secret = match (secret.map(Secret::new), profile_id) {
        (Some(s), _) => Some(s),
        (None, Some(id)) if auth != AuthKind::None => {
            let stored_url = state.store.lock().unwrap().profile(id)?.url;
            if !loki::same_origin(&stored_url, &url) {
                return Err(Error::SecretReentry);
            }
            state.secret(id)?
        }
        (None, _) => None,
    };
    let http = state.http(tls_insecure, normalize_ca(ca_cert).as_deref())?;
    loki::grafana_datasources(&http, &url, auth, username, secret).await
}

#[tauri::command]
pub async fn list_labels(state: State<'_, AppState>, profile_id: i64, start_ms: i64, end_ms: i64) -> Result<Vec<String>> {
    state.client(profile_id)?.labels(ms_to_ns(start_ms), ms_to_ns(end_ms)).await
}

#[tauri::command]
pub async fn label_values(
    state: State<'_, AppState>,
    profile_id: i64,
    name: String,
    selector: Option<String>,
    start_ms: i64,
    end_ms: i64,
) -> Result<Vec<String>> {
    state
        .client(profile_id)?
        .label_values(&name, selector.as_deref(), ms_to_ns(start_ms), ms_to_ns(end_ms))
        .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)] // each argument is a named field of the JS call
pub async fn query_logs(
    state: State<'_, AppState>,
    profile_id: i64,
    query: String,
    start_ms: i64,
    end_ms: i64,
    limit: usize,
    direction: Direction,
    // Live-update polls pass `false` so they don't rewrite history every few seconds.
    record_history: Option<bool>,
) -> Result<LogQueryResult> {
    if query.trim().is_empty() {
        return Err(Error::EmptyQuery);
    }
    let client = state.client(profile_id)?;
    if record_history.unwrap_or(true) {
        state.store.lock().unwrap().add_history(query.trim(), Some(profile_id))?;
    }
    client.query_logs(query.trim(), ms_to_ns(start_ms), ms_to_ns(end_ms), limit.clamp(1, MAX_LIMIT), direction).await
}

#[tauri::command]
pub async fn query_volume(
    state: State<'_, AppState>,
    profile_id: i64,
    query: String,
    start_ms: i64,
    end_ms: i64,
    step_s: u64,
) -> Result<Vec<(f64, f64)>> {
    state
        .client(profile_id)?
        .volume(query.trim(), ms_to_ns(start_ms), ms_to_ns(end_ms), step_s.max(1))
        .await
}

#[tauri::command]
pub fn list_saved_queries(state: State<AppState>) -> Result<Vec<SavedQuery>> {
    state.store.lock().unwrap().saved_queries()
}

#[tauri::command]
pub fn save_query(state: State<AppState>, query: SavedQuery) -> Result<i64> {
    state.store.lock().unwrap().save_query(&query)
}

#[tauri::command]
pub fn delete_query(state: State<AppState>, id: i64) -> Result<()> {
    state.store.lock().unwrap().delete_query(id)
}

#[tauri::command]
pub fn list_history(state: State<AppState>) -> Result<Vec<HistoryItem>> {
    state.store.lock().unwrap().history()
}

#[tauri::command]
pub fn clear_history(state: State<AppState>) -> Result<()> {
    state.store.lock().unwrap().clear_history()
}

/// OS UI language as a BCP 47 tag (e.g. "pl-PL"); the WebView's `navigator.language` doesn't reflect it reliably.
#[tauri::command]
pub fn system_locale() -> Option<String> {
    sys_locale::get_locale()
}

/// Rebuilds the macOS app menu with translated labels. No-op on other platforms.
#[tauri::command]
pub fn set_menu_labels(app: AppHandle, labels: MenuLabels) -> Result<()> {
    #[cfg(target_os = "macos")]
    app.set_menu(crate::menu::build(&app, &labels).map_err(|e| Error::Menu(e.to_string()))?)
        .map_err(|e| Error::Menu(e.to_string()))?;
    #[cfg(not(target_os = "macos"))]
    let _ = (app, labels);
    Ok(())
}
