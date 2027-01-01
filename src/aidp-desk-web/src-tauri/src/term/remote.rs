//! Daemon-hosted terminals: HTTP (ureq) + SSE stream of `/api/terminals/{id}/stream`.
use aidp_daemon_client::{bearer, AUTHORIZATION};
use base64::Engine as _;
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

#[derive(Clone)]
pub struct Api {
    base: String,
    token: Option<String>,
    agent: ureq::Agent,
    stream_agent: ureq::Agent,
}

impl Api {
    pub fn new(base: String, token: Option<String>) -> Self {
        let b = || ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(3));
        Api {
            base,
            token: token.filter(|t| !t.is_empty()),
            agent: b().timeout(Duration::from_secs(20)).build(),
            stream_agent: b().timeout_read(Duration::from_secs(5)).build(),
        }
    }

    fn req(&self, agent: &ureq::Agent, method: &str, path: &str) -> ureq::Request {
        let r = agent.request(method, &format!("{}/api{path}", self.base));
        match self.token.as_deref().and_then(bearer) {
            Some(value) => r.set(AUTHORIZATION, &value),
            None => r,
        }
    }

    /// JSON call; an empty answer is `Null`. Errors are readable strings.
    pub fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        // ureq is built without TLS: say so instead of a bare "daemon injoignable".
        if self.base.starts_with("https://") {
            return Err(
                "https non pris en charge par le Desk : utiliser http:// dans aidp-desk.json"
                    .into(),
            );
        }
        let r = self
            .req(&self.agent, method, path)
            .set("Accept", "application/json");
        let res = match body {
            Some(b) => r
                .set("Content-Type", "application/json")
                .send_string(&b.to_string()),
            None if method == "GET" => r.call(),
            None => r.send_string(""),
        };
        match res {
            Ok(r) => {
                let text = r.into_string().map_err(|e| e.to_string())?;
                if text.trim().is_empty() {
                    return Ok(Value::Null);
                }
                serde_json::from_str(&text).map_err(|e| e.to_string())
            }
            Err(ureq::Error::Status(code, r)) => {
                let msg = r
                    .into_string()
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .and_then(|v| v["error"].as_str().map(String::from));
                Err(msg.unwrap_or_else(|| format!("HTTP {code}")))
            }
            Err(_) => Err("daemon injoignable".into()),
        }
    }

    pub fn open_stream(&self, path: &str) -> Result<Box<dyn Read + Send>, StreamErr> {
        if self.base.starts_with("https://") {
            return Err(StreamErr::Fatal);
        }
        self.req(&self.stream_agent, "GET", path)
            .set("Accept", "text/event-stream")
            .call()
            .map(|r| Box::new(r.into_reader()) as Box<dyn Read + Send>)
            .map_err(|e| match e {
                ureq::Error::Status(404 | 410, _) => StreamErr::Fatal,
                _ => StreamErr::Retry,
            })
    }
}

/// Why a stream did not open: `Fatal` (terminal gone, https unsupported) ends the reader, `Retry` reconnects.
#[derive(Debug, PartialEq)]
pub enum StreamErr {
    Fatal,
    Retry,
}

/// Line-by-line SSE parser (`data:` lines only; a blank line ends an event).
#[derive(Default)]
pub struct SseParser {
    data: String,
    has_data: bool,
}

impl SseParser {
    pub fn push_line(&mut self, line: &str) -> Option<String> {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            let had = std::mem::take(&mut self.has_data);
            let data = std::mem::take(&mut self.data);
            return had.then_some(data);
        }
        if let Some(rest) = line.strip_prefix("data:") {
            if self.has_data {
                self.data.push('\n');
            }
            self.data.push_str(rest.strip_prefix(' ').unwrap_or(rest));
            self.has_data = true;
        }
        None
    }
}

#[derive(Debug, PartialEq)]
pub enum Ev {
    Data(Vec<u8>),
    Exit(Option<i32>),
}

/// `{"type":"data","b64":...}` / `{"type":"exit","code":N}`.
pub fn parse_event(payload: &str) -> Option<Ev> {
    let v: Value = serde_json::from_str(payload).ok()?;
    match v["type"].as_str()? {
        "data" => base64::engine::general_purpose::STANDARD
            .decode(v["b64"].as_str()?)
            .ok()
            .map(Ev::Data),
        "exit" => Some(Ev::Exit(v["code"].as_i64().map(|c| c as i32))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sse_events() {
        let mut p = SseParser::default();
        assert_eq!(p.push_line(": ping\n"), None);
        assert_eq!(
            p.push_line("data: {\"type\":\"data\",\"b64\":\"aGk=\"}\n"),
            None
        );
        let ev = p.push_line("\n").unwrap();
        assert_eq!(parse_event(&ev), Some(Ev::Data(b"hi".to_vec())));
        assert_eq!(
            parse_event("{\"type\":\"exit\",\"code\":3}"),
            Some(Ev::Exit(Some(3)))
        );
        assert_eq!(parse_event("{\"type\":\"x\"}"), None);
    }
}
