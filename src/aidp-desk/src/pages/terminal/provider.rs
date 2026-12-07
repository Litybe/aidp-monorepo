//! Providers the new-session picker offers: the daemon's `sessionPickable` entries of `GET /settings/providers`.
use crate::providers::ProvidersView;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    pub id: String,
    pub claude: bool,
    pub found: bool,
}

/// Claude alone, until the daemon has answered.
pub fn fallback() -> Vec<Provider> {
    vec![Provider {
        id: "claude".into(),
        claude: true,
        found: true,
    }]
}

pub fn from_view(view: &ProvidersView) -> Vec<Provider> {
    let out: Vec<Provider> = view
        .providers
        .iter()
        .filter(|p| p.session_pickable)
        .map(|p| Provider {
            id: p.id.clone(),
            claude: p.runner.as_deref() == Some("claude"),
            found: p.found,
        })
        .collect();
    if out.is_empty() {
        fallback()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ProviderInfo;

    fn info(id: &str, runner: &str, pickable: bool, found: bool) -> ProviderInfo {
        ProviderInfo {
            id: id.into(),
            runner: Some(runner.into()),
            session_pickable: pickable,
            found,
            ..Default::default()
        }
    }

    #[test]
    fn keeps_only_pickable_entries() {
        let view = ProvidersView {
            providers: vec![
                info("claude", "claude", true, true),
                info("hermes-art-agy", "hermes", false, true),
                info("agy", "antigravity", true, false),
            ],
            ..Default::default()
        };
        let l = from_view(&view);
        let ids: Vec<_> = l.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["claude", "agy"]);
        assert!(l[0].claude && l[0].found && !l[1].claude && !l[1].found);
    }

    #[test]
    fn empty_view_falls_back_to_claude() {
        assert_eq!(from_view(&ProvidersView::default()), fallback());
    }
}
