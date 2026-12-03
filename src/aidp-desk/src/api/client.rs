//! Blocking HTTP client of the daemon (`/api/...`). Cheap to clone; shared by workers and the SSE thread.
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// No answer (network error, or a non-JSON 5xx).
    Unreachable,
    /// The daemon accepted the connection but did not answer in time.
    Timeout,
    /// The daemon answered an error. `errors` lists the 400 validation messages, when any.
    Http {
        status: u16,
        code: Option<String>,
        message: String,
        errors: Vec<String>,
    },
    /// The daemon answered something unreadable.
    Parse(String),
}

impl ApiError {
    pub fn is_unreachable(&self) -> bool {
        matches!(self, ApiError::Unreachable)
    }
    pub fn status(&self) -> Option<u16> {
        match self {
            ApiError::Http { status, .. } => Some(*status),
            _ => None,
        }
    }
    /// Route absent on this daemon (404/405): show "bientôt disponible", not an error.
    pub fn is_not_found(&self) -> bool {
        matches!(self.status(), Some(404 | 405))
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Unreachable => f.write_str("daemon injoignable"),
            ApiError::Timeout => f.write_str("daemon lent, réessayer"),
            ApiError::Http {
                message, errors, ..
            } if !errors.is_empty() => {
                write!(f, "{message} ({})", errors.join(" ; "))
            }
            ApiError::Http { message, .. } => f.write_str(message),
            ApiError::Parse(_) => f.write_str("réponse illisible"),
        }
    }
}

static READ_ONLY: AtomicBool = AtomicBool::new(false);

/// Refuses every POST / PUT / PATCH from now on (self-check mode).
pub fn set_read_only() {
    READ_ONLY.store(true, Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
        }
    }
}

struct Cfg {
    base: String,
    token: Option<String>,
}

struct Inner {
    agent: ureq::Agent,
    stream_agent: ureq::Agent,
    cfg: RwLock<Cfg>,
    unauthorized: AtomicBool,
}

#[derive(Clone)]
pub struct Client(Arc<Inner>);

const MAX_BODY: u64 = 16 * 1024 * 1024;
/// Total deadline per request (not for the SSE agent): a trickling body cannot hold a worker forever.
const REQUEST_DEADLINE: Duration = Duration::from_secs(60);

fn is_timeout(e: &ureq::Error) -> bool {
    let mut src: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(e);
    while let Some(s) = src {
        if let Some(io) = s.downcast_ref::<std::io::Error>() {
            return matches!(
                io.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            );
        }
        src = s.source();
    }
    false
}

impl Client {
    pub fn new(base: &str, token: Option<String>) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(3))
            .timeout_read(Duration::from_secs(20))
            .timeout_write(Duration::from_secs(20))
            .timeout(REQUEST_DEADLINE)
            .build();
        // Streams: read timeout well above the daemon's 25 s keepalive, so a briefly stalled daemon is not a reconnect.
        let stream_agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(3))
            .timeout_read(Duration::from_secs(45))
            .build();
        let cfg = Cfg {
            base: base.trim_end_matches('/').to_string(),
            token: token.filter(|t| !t.is_empty()),
        };
        Client(Arc::new(Inner {
            agent,
            stream_agent,
            cfg: RwLock::new(cfg),
            unauthorized: AtomicBool::new(false),
        }))
    }

    /// Changes the daemon and/or token for every later request; clears the login state.
    pub fn set_auth(&self, base: &str, token: Option<String>) {
        let mut cfg = self.0.cfg.write().unwrap();
        cfg.base = base.trim_end_matches('/').to_string();
        cfg.token = token.filter(|t| !t.is_empty());
        self.0.unauthorized.store(false, Ordering::Relaxed);
    }

    pub fn base(&self) -> String {
        self.0.cfg.read().unwrap().base.clone()
    }
    pub fn has_token(&self) -> bool {
        self.0.cfg.read().unwrap().token.is_some()
    }
    /// A route answered 401: the app shows the login screen.
    pub fn unauthorized(&self) -> bool {
        self.0.unauthorized.load(Ordering::Relaxed)
    }

    fn url_and_auth(&self, path: &str) -> (String, Option<String>) {
        let cfg = self.0.cfg.read().unwrap();
        (
            format!("{}/api{path}", cfg.base),
            cfg.token.as_ref().map(|t| format!("Bearer {t}")),
        )
    }

    fn map_err(&self, e: ureq::Error) -> ApiError {
        match e {
            ureq::Error::Status(code, resp) => {
                if code == 401 {
                    self.0.unauthorized.store(true, Ordering::Relaxed);
                }
                let json = resp
                    .header("content-type")
                    .is_some_and(|c| c.contains("application/json"));
                if !json {
                    return if code >= 500 {
                        ApiError::Unreachable
                    } else {
                        ApiError::Http {
                            status: code,
                            code: None,
                            message: format!("HTTP {code}"),
                            errors: vec![],
                        }
                    };
                }
                let body: Value = resp
                    .into_string()
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or(Value::Null);
                ApiError::Http {
                    status: code,
                    code: body.get("code").and_then(Value::as_str).map(str::to_string),
                    message: body
                        .get("error")
                        .and_then(Value::as_str)
                        .map_or(format!("HTTP {code}"), str::to_string),
                    errors: validation_errors(&body),
                }
            }
            ureq::Error::Transport(_) if is_timeout(&e) => ApiError::Timeout,
            ureq::Error::Transport(_) => ApiError::Unreachable,
        }
    }

    fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<ureq::Response, ApiError> {
        if method != Method::Get && READ_ONLY.load(Ordering::Relaxed) {
            return Err(ApiError::Http {
                status: 0,
                code: None,
                message: "mode lecture seule (AIDP_DESK_SHOTS)".into(),
                errors: vec![],
            });
        }
        let (url, auth) = self.url_and_auth(path);
        let mut req = self
            .0
            .agent
            .request(method.as_str(), &url)
            .set("Accept", "application/json");
        if let Some(a) = auth {
            req = req.set("Authorization", &a);
        }
        let res = match (method, body) {
            (Method::Get, _) => req.call(),
            (_, Some(b)) => req
                .set("Content-Type", "application/json")
                .send_string(&b.to_string()),
            (_, None) => req.send_string(""),
        };
        res.map_err(|e| self.map_err(e))
    }

    fn json<T: DeserializeOwned>(res: ureq::Response) -> Result<T, ApiError> {
        let text = res.into_string().map_err(|_| ApiError::Unreachable)?;
        let text = if text.trim().is_empty() {
            "null"
        } else {
            &text
        };
        serde_json::from_str(text).map_err(|e| ApiError::Parse(e.to_string()))
    }

    /// `GET /api<path>`.
    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        Self::json(self.call(Method::Get, path, None)?)
    }

    /// POST / PUT / PATCH with an optional JSON body; an empty answer parses as `null`.
    pub fn send<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<T, ApiError> {
        Self::json(self.call(method, path, body)?)
    }

    /// `GET /api<path>` as text (Markdown artefacts).
    pub fn get_text(&self, path: &str) -> Result<String, ApiError> {
        self.call(Method::Get, path, None)?
            .into_string()
            .map_err(|_| ApiError::Unreachable)
    }

    /// `GET /api<path>` raw bytes, capped at 16 MB (images).
    pub fn get_bytes(&self, path: &str) -> Result<Vec<u8>, ApiError> {
        let mut out = Vec::new();
        self.call(Method::Get, path, None)?
            .into_reader()
            .take(MAX_BODY)
            .read_to_end(&mut out)
            .map_err(|_| ApiError::Unreachable)?;
        Ok(out)
    }

    /// Opens a long-lived `GET /api<path>` (SSE); reads time out every 5 s (`ErrorKind::TimedOut`/`WouldBlock`).
    pub fn open_stream(&self, path: &str) -> Result<Box<dyn Read + Send>, ApiError> {
        let (url, auth) = self.url_and_auth(path);
        let mut req = self
            .0
            .stream_agent
            .get(&url)
            .set("Accept", "text/event-stream");
        if let Some(a) = auth {
            req = req.set("Authorization", &a);
        }
        req.call()
            .map(|r| Box::new(r.into_reader()) as Box<dyn Read + Send>)
            .map_err(|e| self.map_err(e))
    }
}

fn validation_errors(body: &Value) -> Vec<String> {
    let Some(list) = body
        .get("errors")
        .or_else(|| body.get("details"))
        .or_else(|| body.get("issues"))
        .and_then(Value::as_array)
    else {
        return vec![];
    };
    list.iter()
        .filter_map(|e| match e {
            Value::String(s) => Some(s.clone()),
            Value::Object(o) => {
                let msg = o.get("message").and_then(Value::as_str)?;
                // `path: message` when the daemon names the faulty field (pages split it back).
                let path = ["path", "field", "key"]
                    .iter()
                    .find_map(|k| o.get(*k).and_then(Value::as_str))
                    .filter(|p| !p.is_empty());
                Some(path.map_or(msg.to_string(), |p| format!("{p}: {msg}")))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_list() {
        let i: Value = serde_json::json!({"error":"bad","issues":[{"key":"daemon.max_chain_depth","message":"m"}]});
        assert_eq!(
            validation_errors(&i),
            vec!["daemon.max_chain_depth: m".to_string()]
        );
        let b: Value = serde_json::json!({"error":"bad","errors":["a",{"message":"b"},3]});
        assert_eq!(validation_errors(&b), vec!["a", "b"]);
        assert!(validation_errors(&Value::Null).is_empty());
    }

    #[test]
    fn timeout_message() {
        assert_eq!(ApiError::Timeout.to_string(), "daemon lent, réessayer");
        assert!(!ApiError::Timeout.is_unreachable());
    }

    #[test]
    fn unreachable_on_closed_port() {
        let c = Client::new("http://127.0.0.1:1", None);
        assert_eq!(c.get::<Value>("/x"), Err(ApiError::Unreachable));
    }
}
