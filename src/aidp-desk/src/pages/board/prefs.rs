//! Board preferences (the Tous / Dev / Bugs choice), in `aidp-desk-board.json` next to `aidp-desk.json`.
use super::columns::Kind;
use std::path::PathBuf;

fn path() -> PathBuf {
    std::env::var_os("AIDP_DESK_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(PathBuf::from))
        })
        .unwrap_or_default()
        .join("aidp-desk-board.json")
}

fn parse(s: &str) -> Kind {
    serde_json::from_str::<serde_json::Value>(s)
        .ok()
        .and_then(|v| v["kind"].as_str().map(Kind::parse))
        .unwrap_or_default()
}

pub fn load_kind() -> Kind {
    std::fs::read_to_string(path()).map_or(Kind::All, |s| parse(&s))
}

/// Best effort: a read-only folder just loses the choice.
pub fn save_kind(kind: Kind) {
    let _ = std::fs::write(path(), format!(r#"{{"kind":"{}"}}"#, kind.id()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kind() {
        assert_eq!(parse(r#"{"kind":"bug"}"#), Kind::Bug);
        assert_eq!(parse(r#"{"kind":"dev"}"#), Kind::Dev);
        assert_eq!(parse(r#"{"kind":"x"}"#), Kind::All);
        assert_eq!(parse("garbage"), Kind::All);
    }
}
