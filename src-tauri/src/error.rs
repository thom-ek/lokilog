use serde::{Serialize, Serializer};

/// Errors returned to the UI. They serialize as `{code, message, status?, detail?}`;
/// the frontend translates by `code` and falls back to the English `message`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Http(String),
    #[error("server returned HTTP {status}: {body}")]
    Api { status: u16, body: String },
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("credential store error: {0}")]
    Keyring(#[from] keyring::Error),
    #[error("invalid JSON response: {0}")]
    InvalidJson(String),
    #[error("query returned a \"{0}\" result; enter a log query, not a metric query")]
    MetricQuery(String),
    #[error("unexpected Loki response (missing data.resultType)")]
    UnexpectedResponse,
    #[error("the Grafana connection has no Loki datasource selected")]
    NoDatasource,
    #[error("connection {0} not found")]
    ProfileNotFound(i64),
    #[error("the query is empty")]
    EmptyQuery,
    #[error("invalid server address: {0}")]
    InvalidUrl(String),
    #[error("the server address changed; enter the password or token again")]
    SecretReentry,
    #[error("the server response is too large")]
    ResponseTooLarge,
    #[error("invalid CA certificate: {0}")]
    InvalidCaCert(String),
    #[error("menu error: {0}")]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))] // the app menu is macOS-only
    Menu(String),
}

impl Error {
    fn code(&self) -> &'static str {
        match self {
            Error::Http(_) => "http",
            Error::Api { .. } => "api",
            Error::Db(_) => "db",
            Error::Keyring(_) => "keyring",
            Error::InvalidJson(_) => "invalid_json",
            Error::MetricQuery(_) => "metric_query",
            Error::UnexpectedResponse => "unexpected_response",
            Error::NoDatasource => "no_datasource",
            Error::ProfileNotFound(_) => "profile_not_found",
            Error::EmptyQuery => "empty_query",
            Error::InvalidUrl(_) => "invalid_url",
            Error::SecretReentry => "secret_reentry",
            Error::ResponseTooLarge => "response_too_large",
            Error::InvalidCaCert(_) => "invalid_ca_cert",
            Error::Menu(_) => "menu",
        }
    }

    fn detail(&self) -> Option<String> {
        match self {
            Error::Http(s) | Error::InvalidJson(s) | Error::MetricQuery(s) | Error::Menu(s) | Error::InvalidUrl(s) | Error::InvalidCaCert(s) => {
                Some(s.clone())
            }
            Error::Api { body, .. } => Some(body.clone()),
            Error::Db(e) => Some(e.to_string()),
            Error::Keyring(e) => Some(e.to_string()),
            Error::ProfileNotFound(id) => Some(id.to_string()),
            Error::UnexpectedResponse
            | Error::NoDatasource
            | Error::EmptyQuery
            | Error::SecretReentry
            | Error::ResponseTooLarge => None,
        }
    }
}

impl From<reqwest::Error> for Error {
    fn from(err: reqwest::Error) -> Self {
        // reqwest's top-level message is terse; include the source chain (DNS, TLS, refused, ...).
        let mut msg = err.to_string();
        let mut source = std::error::Error::source(&err);
        while let Some(s) = source {
            msg.push_str(": ");
            msg.push_str(&s.to_string());
            source = s.source();
        }
        Error::Http(msg)
    }
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Error::InvalidJson(err.to_string())
    }
}

#[derive(Serialize)]
struct WireError {
    code: &'static str,
    message: String,
    status: Option<u16>,
    detail: Option<String>,
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        WireError {
            code: self.code(),
            message: self.to_string(),
            status: match self {
                Error::Api { status, .. } => Some(*status),
                _ => None,
            },
            detail: self.detail(),
        }
        .serialize(serializer)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
