//! LLM providers the new-session picker offers: built-in Claude plus the `providers` of `~/.aidp/config.json`
//! (runner `claude`, `gemini`, `antigravity` or `hermes`). Picker list and CLI presence only: the daemon asks each
//! provider for the command that starts or resumes its sessions.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runner {
    Claude,
    Gemini,
    Antigravity,
    Hermes,
}

impl Runner {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "claude" => Some(Self::Claude),
            "gemini" => Some(Self::Gemini),
            "antigravity" => Some(Self::Antigravity),
            "hermes" => Some(Self::Hermes),
            _ => None,
        }
    }
    /// Default program, for the presence check only; `gemini.cmd` because ConPTY cannot run the `.ps1` shim.
    fn program(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Gemini => "gemini.cmd",
            Self::Antigravity => "agy",
            Self::Hermes => "hermes",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Provider {
    pub id: String,
    pub runner: Runner,
    program: Option<String>,
}

/// True when `prog` (with any PATHEXT extension) exists in a PATH directory.
fn on_path(prog: &str) -> bool {
    let exts = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD".into());
    // Bare name only when it already has an extension (`gemini.cmd`): an extensionless shim is not runnable.
    let bare = prog.contains('.').then_some("");
    let exts: Vec<&str> = bare.into_iter().chain(exts.split(';')).collect();
    std::env::var_os("PATH").is_some_and(|p| {
        std::env::split_paths(&p)
            .any(|d| exts.iter().any(|e| d.join(format!("{prog}{e}")).is_file()))
    })
}

impl Provider {
    fn builtin(id: &str, runner: Runner) -> Self {
        Provider {
            id: id.into(),
            runner,
            program: None,
        }
    }

    /// The CLI can be started: a configured program that exists or is on PATH, a default program on PATH
    /// (the claude runner is always offered).
    pub fn found(&self) -> bool {
        match &self.program {
            Some(p) => std::path::Path::new(p).is_file() || on_path(p),
            None => self.runner == Runner::Claude || on_path(self.runner.program()),
        }
    }
}

/// Hermes entries the picker offers; the other Hermes profiles (`hermes-ro-*`, `hermes-art-*`…) serve the flows only.
const PICKER_HERMES: [&str; 4] = ["hermes", "hermes-agy", "hermes-claude", "hermes-free"];

/// Picker list: built-in Claude, then the config entries with a known runner (all four runners when no config).
pub fn from_config(cfg: Option<&Value>) -> Vec<Provider> {
    let Some(map) = cfg
        .and_then(|c| c.get("providers"))
        .and_then(Value::as_object)
    else {
        let mut v = vec![Provider::builtin("claude", Runner::Claude)];
        for (id, r) in [
            ("gemini", Runner::Gemini),
            ("antigravity", Runner::Antigravity),
            ("hermes", Runner::Hermes),
        ] {
            if on_path(r.program()) {
                v.push(Provider::builtin(id, r));
            }
        }
        return v;
    };
    let mut out = vec![Provider::builtin("claude", Runner::Claude)];
    for (id, v) in map {
        let runner = match v.get("runner").and_then(Value::as_str) {
            Some(r) => Runner::parse(r),
            None if id == "claude" => Some(Runner::Claude),
            None => None,
        };
        let Some(runner) = runner else { continue };
        let p = Provider {
            id: id.clone(),
            runner,
            program: v.get("program").and_then(Value::as_str).map(Into::into),
        };
        match out.iter_mut().find(|o| o.id == *id) {
            Some(o) => *o = p,
            None => out.push(p),
        }
    }
    out.retain(|p| p.runner != Runner::Hermes || PICKER_HERMES.contains(&p.id.as_str()));
    out
}

pub fn list() -> Vec<Provider> {
    let v = std::env::var_os("USERPROFILE")
        .map(|h| std::path::Path::new(&h).join(".aidp").join("config.json"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Value>(&s).ok());
    from_config(v.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_keeps_known_runners() {
        assert!(from_config(None).iter().any(|p| p.id == "claude"));
        let c = serde_json::json!({"providers": {"default": "claude",
            "free": {"runner": "claude"}, "g": {"runner": "gemini"},
            "bad": {"runner": "x"}, "fake": {},
            "q": {"runner": "antigravity", "program": "C:/nope/agy.exe"},
            "hermes-agy": {"runner": "hermes"}, "hermes-art-agy": {"runner": "hermes"}}});
        let l = from_config(Some(&c));
        let ids: Vec<_> = l.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["claude", "free", "g", "hermes-agy", "q"]);
        assert!(l[0].found() && !l[4].found());
    }
}
