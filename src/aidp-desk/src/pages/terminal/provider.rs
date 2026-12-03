//! LLM providers a terminal tab can run: built-in Claude plus the `providers` of `~/.aidp/config.json`
//! (runner `claude`, `gemini` or `antigravity`). Read locally: the settings API redacts secrets.
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runner {
    Claude,
    Gemini,
    Antigravity,
}

impl Runner {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "claude" => Some(Self::Claude),
            "gemini" => Some(Self::Gemini),
            "antigravity" => Some(Self::Antigravity),
            _ => None,
        }
    }
    /// Default program; `gemini.cmd` because ConPTY cannot run the `.ps1` shim. Override with `program` in config.
    fn program(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Gemini => "gemini.cmd",
            Self::Antigravity => "agy",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Provider {
    pub id: String,
    pub runner: Runner,
    program: Option<String>,
    args: Vec<String>,
    env: HashMap<String, String>,
    /// target var -> source var name; the source is read from the desk process environment (not the shell's).
    env_from: HashMap<String, String>,
}

/// PowerShell single-quoted string literal.
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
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
            args: vec![],
            env: HashMap::new(),
            env_from: HashMap::new(),
        }
    }

    /// `powershell -Command` line (the id is validated: it ends up in a command line). `cmd` and `extra`
    /// are the desk's Claude settings, used by the claude runner only.
    pub fn line(&self, cmd: &str, extra: &str, resume: Option<&str>, fresh: bool) -> String {
        let claude = self.runner == Runner::Claude;
        let mut parts = vec![
            "&".to_string(),
            match (&self.program, claude) {
                (Some(p), _) => ps_quote(p),
                (None, true) => cmd.into(),
                (None, false) => self.runner.program().into(),
            },
        ];
        parts.extend(self.args.iter().map(|a| ps_quote(a)));
        // Only the claude runner takes a pre-allocated/resumable session id; gemini and antigravity cannot.
        if claude {
            parts.push(extra.trim().into());
            if let Some(id) = resume.filter(|i| {
                !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            }) {
                parts.push(if fresh { "--session-id" } else { "--resume" }.into());
                parts.push(id.into());
            }
        }
        parts.retain(|p| !p.trim().is_empty());
        parts.join(" ")
    }

    /// The CLI can be started: a configured program that exists or is on PATH, a default program on PATH
    /// (the claude runner is always offered: the desk's own command setting decides).
    pub fn found(&self) -> bool {
        match &self.program {
            Some(p) => std::path::Path::new(p).is_file() || on_path(p),
            None => self.runner == Runner::Claude || on_path(self.runner.program()),
        }
    }

    /// `env` plus each `env_from` read from this process's environment. Error names the variable, never a value.
    pub fn resolved_env(&self) -> Result<HashMap<String, String>, String> {
        let mut e = self.env.clone();
        for (target, source) in &self.env_from {
            match std::env::var(source) {
                Ok(v) if !v.is_empty() => {
                    e.insert(target.clone(), v);
                }
                _ => return Err(format!("variable d'environnement {source} absente ou vide")),
            }
        }
        Ok(e)
    }
}

/// Picker list: built-in Claude, then the config entries with a known runner (all three runners when no config).
pub fn from_config(cfg: Option<&Value>) -> Vec<Provider> {
    let Some(map) = cfg
        .and_then(|c| c.get("providers"))
        .and_then(Value::as_object)
    else {
        let mut v = vec![Provider::builtin("claude", Runner::Claude)];
        for (id, r) in [
            ("gemini", Runner::Gemini),
            ("antigravity", Runner::Antigravity),
        ] {
            if on_path(r.program()) {
                v.push(Provider::builtin(id, r));
            }
        }
        return v;
    };
    let strs = |v: &Value, k: &str| -> HashMap<String, String> {
        v.get(k)
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default()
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
            args: v
                .get("args")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(Into::into))
                        .collect()
                })
                .unwrap_or_default(),
            env: strs(v, "env"),
            env_from: strs(v, "env_from"),
        };
        match out.iter_mut().find(|o| o.id == *id) {
            Some(o) => *o = p,
            None => out.push(p),
        }
    }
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
    fn list_and_lines() {
        assert!(from_config(None).iter().any(|p| p.id == "claude"));
        let c = serde_json::json!({"providers": {"default": "claude",
            "free": {"runner": "claude", "env": {"A": "b"}, "env_from": {"T": "AIDP_DESK_NOPE_XYZ"}},
            "g": {"runner": "gemini"}, "bad": {"runner": "x"}, "fake": {},
            "q": {"runner": "antigravity", "program": "C:\\a b\\it's.exe", "args": ["x y", "i'm"]}}});
        let l = from_config(Some(&c));
        let ids: Vec<_> = l.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["claude", "free", "g", "q"]);
        assert_eq!(
            l[3].line("claude", "", Some("c1"), false),
            r"& 'C:\a b\it''s.exe' 'x y' 'i''m'"
        );
        assert_eq!(
            l[1].line("claude", "", Some("ab-1"), true),
            "& claude --session-id ab-1"
        );
        assert_eq!(
            l[0].line("claude", "--x", Some("ab-1"), true),
            "& claude --x --session-id ab-1"
        );
        assert_eq!(
            l[2].line("claude", "--x", Some("ab-1"), false),
            "& gemini.cmd"
        );
        assert_eq!(l[0].line("claude", "", Some("a; rm"), false), "& claude");
        assert_eq!(
            l[0].line("claude", " --x ", Some("ab-1"), false),
            "& claude --x --resume ab-1"
        );
        let e = l[1].resolved_env().unwrap_err();
        assert!(e.contains("AIDP_DESK_NOPE_XYZ"));
    }

    #[test]
    fn env_and_env_from_resolve() {
        let c = serde_json::json!({"providers": {"free": {"runner": "claude",
            "env": {"A": "b"}, "env_from": {"T": "PATH"}},
            "agy": {"runner": "antigravity", "program": "C:/nope/agy.exe"}}});
        let l = from_config(Some(&c));
        let by = |id: &str| l.iter().find(|p| p.id == id).unwrap();
        let e = by("free").resolved_env().unwrap();
        assert_eq!(e["A"], "b");
        assert_eq!(e["T"], std::env::var("PATH").unwrap());
        assert_eq!(by("free").line("claude", "", None, false), "& claude");
        assert!(by("claude").found() && !by("agy").found());
    }
}
