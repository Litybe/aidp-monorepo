//! Update check once per launch: waits for the daemon, forces the release check and download,
//! then asks for an `idle` apply (the watcher in `update_watch` does the swap).

use crate::config::{updates_dir, Config};
use crate::graceful;
use crate::jobs::{log, Tx};
use aidp_api_types::models::constants::update_package::APPLY_FILE;
use aidp_api_types::models::update_apply_request::UpdateApplyRequest;
use aidp_api_types::{models::enums::update_when::UpdateWhen, UpdateState};
use aidp_daemon_client::{loopback_url, TOKEN_HEADER, UPDATE_PATH};
use serde::de::value::Error as ValueError;
use serde::de::IntoDeserializer;
use serde::Deserialize;
use std::path::Path;
use std::thread;
use std::time::Duration;

const DAEMON_WAIT: Duration = Duration::from_secs(120);
const DOWNLOAD_WAIT: Duration = Duration::from_secs(600);
const POLL: Duration = Duration::from_secs(2);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const NO_ERROR_TEXT: &str = "erreur inconnue";

/// The fields of `GET /api/update` this check reads.
#[derive(Debug, Clone, Deserialize)]
pub struct Status {
    pub current: String,
    #[serde(default)]
    pub latest: Option<String>,
    #[serde(default)]
    pub available: bool,
    pub state: String,
    #[serde(default)]
    pub error: Option<String>,
}

/// What the check needs from the daemon.
pub trait Daemon {
    fn status(&self) -> Option<Status>;
    fn download(&self) -> Result<(), String>;
    fn apply_idle(&self) -> Result<(), String>;
}

/// Next move for one status answer.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Wait,
    UpToDate(String),
    Apply(String),
    Busy,
    Failed(String),
}

pub fn judge(status: &Status) -> Verdict {
    let state: Result<UpdateState, ValueError> =
        UpdateState::deserialize(status.state.as_str().into_deserializer());
    match state {
        Ok(UpdateState::Downloaded) => Verdict::Apply(status.latest.clone().unwrap_or_default()),
        Ok(UpdateState::Error) => Verdict::Failed(
            status
                .error
                .clone()
                .unwrap_or_else(|| NO_ERROR_TEXT.to_string()),
        ),
        Ok(UpdateState::Pending | UpdateState::Applying) => Verdict::Busy,
        Ok(UpdateState::Idle) if !status.available => Verdict::UpToDate(status.current.clone()),
        _ => Verdict::Wait,
    }
}

/// Runs the check; `log` gets one French line per step, `pause` sleeps between polls.
pub fn run(
    api: &dyn Daemon,
    apply_exists: bool,
    daemon_polls: u32,
    download_polls: u32,
    pause: &dyn Fn(),
    say: &dyn Fn(String),
) {
    if apply_exists {
        say("[update] mise à jour déjà en attente, vérification ignorée".into());
        return;
    }
    let mut up = false;
    for _ in 0..daemon_polls {
        if api.status().is_some() {
            up = true;
            break;
        }
        pause();
    }
    if !up {
        say("[update] daemon injoignable, vérification abandonnée".into());
        return;
    }
    say("[update] recherche d'une nouvelle version…".into());
    if let Err(error) = api.download() {
        say(format!("[update] vérification impossible : {error}"));
        return;
    }
    for _ in 0..download_polls {
        pause();
        let Some(status) = api.status() else { continue };
        match judge(&status) {
            Verdict::Wait => {}
            Verdict::UpToDate(current) => return say(format!("[update] À jour ({current})")),
            Verdict::Busy => return say("[update] mise à jour déjà en cours".into()),
            Verdict::Failed(error) => return say(format!("[update] erreur : {error}")),
            Verdict::Apply(version) => {
                say(format!(
                    "[update] Nouvelle version {version} téléchargée, installation…"
                ));
                if let Err(error) = api.apply_idle() {
                    say(format!("[update] installation refusée : {error}"));
                }
                return;
            }
        }
    }
    say("[update] délai dépassé pendant le téléchargement".into());
}

struct Http {
    base: String,
    token: Option<String>,
}

impl Http {
    fn new(cfg: &Config) -> Option<Self> {
        let port = graceful::port_of(&cfg.daemon_url)?;
        let token = cfg
            .lan_access
            .then(|| {
                crate::spec::read_token(Path::new(&cfg.ui_token_file))
                    .ok()
                    .flatten()
            })
            .flatten();
        Some(Self {
            base: loopback_url(port, UPDATE_PATH),
            token,
        })
    }

    fn with_token(&self, call: ureq::Request) -> ureq::Request {
        match &self.token {
            Some(token) => call.set(TOKEN_HEADER, token),
            None => call,
        }
    }

    fn post(&self, path: &str, body: &str) -> Result<(), String> {
        let call = self
            .with_token(ureq::post(&format!("{}{path}", self.base)))
            .timeout(REQUEST_TIMEOUT)
            .set("Content-Type", "application/json");
        match call.send_string(body) {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
            Err(error) => Err(error.to_string()),
        }
    }
}

impl Daemon for Http {
    fn status(&self) -> Option<Status> {
        let text = self
            .with_token(ureq::get(&self.base))
            .timeout(REQUEST_TIMEOUT)
            .call()
            .ok()?
            .into_string()
            .ok()?;
        serde_json::from_str(&text).ok()
    }

    fn download(&self) -> Result<(), String> {
        self.post("/download", "")
    }

    fn apply_idle(&self) -> Result<(), String> {
        self.post("/apply", &apply_body())
    }
}

fn apply_body() -> String {
    let request = UpdateApplyRequest {
        when: UpdateWhen::Idle,
    };
    serde_json::to_string(&request).unwrap_or_default()
}

fn polls(total: Duration) -> u32 {
    (total.as_secs() / POLL.as_secs()) as u32
}

/// Starts the one-shot check when `auto_update_on_start` is on.
pub fn spawn(cfg: &Config, tx: Tx) {
    if !cfg.auto_update_on_start {
        return;
    }
    let Some(api) = Http::new(cfg) else { return };
    let apply_exists = updates_dir(cfg).join(APPLY_FILE).exists();
    thread::spawn(move || {
        run(
            &api,
            apply_exists,
            polls(DAEMON_WAIT),
            polls(DOWNLOAD_WAIT),
            &|| thread::sleep(POLL),
            &|line| log(&tx, line),
        );
    });
}

#[cfg(test)]
#[path = "../tests/unit/auto_update_tests.rs"]
mod wire_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    struct Fake {
        answers: RefCell<VecDeque<Option<Status>>>,
        downloads: Cell<u32>,
        applies: Cell<u32>,
    }

    fn status(state: &str, available: bool) -> Status {
        Status {
            current: "1.0.0".into(),
            latest: Some("1.1.0".into()),
            available,
            state: state.into(),
            error: (state == "error").then(|| "boom".to_string()),
        }
    }

    impl Daemon for Fake {
        fn status(&self) -> Option<Status> {
            self.answers.borrow_mut().pop_front().flatten()
        }
        fn download(&self) -> Result<(), String> {
            self.downloads.set(self.downloads.get() + 1);
            Ok(())
        }
        fn apply_idle(&self) -> Result<(), String> {
            self.applies.set(self.applies.get() + 1);
            Ok(())
        }
    }

    fn check(apply_exists: bool, answers: Vec<Option<Status>>) -> (Fake, Vec<String>) {
        let fake = Fake {
            answers: RefCell::new(answers.into()),
            downloads: Cell::new(0),
            applies: Cell::new(0),
        };
        let lines = RefCell::new(Vec::new());
        run(&fake, apply_exists, 3, 5, &|| {}, &|l| {
            lines.borrow_mut().push(l)
        });
        (fake, lines.into_inner())
    }

    #[test]
    fn up_to_date_logs_and_applies_nothing() {
        let (fake, lines) = check(
            false,
            vec![Some(status("idle", false)); 3].into_iter().collect(),
        );
        assert_eq!((fake.downloads.get(), fake.applies.get()), (1, 0));
        assert!(lines.last().unwrap().contains("À jour (1.0.0)"));
    }

    #[test]
    fn downloaded_requests_an_idle_apply_after_waiting() {
        let answers = vec![
            Some(status("idle", false)),
            Some(status("downloading", true)),
            Some(status("downloaded", true)),
        ];
        let (fake, lines) = check(false, answers);
        assert_eq!((fake.downloads.get(), fake.applies.get()), (1, 1));
        assert!(lines.last().unwrap().contains("1.1.0 téléchargée"));
    }

    #[test]
    fn daemon_error_is_logged_without_apply() {
        let (fake, lines) = check(
            false,
            vec![Some(status("idle", false)), Some(status("error", false))],
        );
        assert_eq!(fake.applies.get(), 0);
        assert!(lines.last().unwrap().contains("erreur : boom"));
    }

    #[test]
    fn existing_apply_file_skips_everything() {
        let (fake, _) = check(true, vec![Some(status("downloaded", true))]);
        assert_eq!((fake.downloads.get(), fake.applies.get()), (0, 0));
    }

    #[test]
    fn unreachable_daemon_gives_up_without_download() {
        let (fake, lines) = check(false, vec![None, None, None]);
        assert_eq!(fake.downloads.get(), 0);
        assert!(lines.last().unwrap().contains("injoignable"));
    }

    #[test]
    fn disabled_flag_defaults_on_for_old_configs() {
        let old: Config = serde_json::from_str("{}").unwrap();
        assert!(old.auto_update_on_start);
        let off: Config = serde_json::from_str(r#"{"auto_update_on_start":false}"#).unwrap();
        assert!(!off.auto_update_on_start);
    }
}
