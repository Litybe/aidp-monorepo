//! PR facts of the header (port of `MergeStateBadge.tsx` logic and the header's PR resolution).
use crate::api::types::issue::{IssueFlow, TicketPr};
use crate::ui::Tone;

#[derive(Debug, PartialEq, Eq)]
pub struct MergeBadge {
    pub label: &'static str,
    pub tone: Tone,
    pub title: &'static str,
}

fn closed(pr: &TicketPr) -> bool {
    let s = pr.state.as_deref().unwrap_or("").to_lowercase();
    s.contains("merged") || s.contains("closed")
}

/// The conflict badge of a PR: `None` once the PR is merged or closed (nothing left to merge).
pub fn merge_badge(pr: Option<&TicketPr>) -> Option<MergeBadge> {
    let pr = pr.filter(|p| !closed(p))?;
    Some(
        if pr.mergeable.as_deref() == Some("conflicting")
            || pr.merge_state_status.as_deref() == Some("dirty")
        {
            MergeBadge {
                label: "Conflits",
                tone: Tone::Danger,
                title: "La PR a des conflits de merge avec sa branche de base",
            }
        } else if pr.mergeable.as_deref() == Some("mergeable") {
            MergeBadge {
                label: "Mergeable",
                tone: Tone::Ok,
                title: "Aucun conflit avec la branche de base",
            }
        } else {
            MergeBadge {
                label: "Inconnu / en calcul",
                tone: Tone::Muted,
                title: "GitHub calcule encore la mergeabilité",
            }
        },
    )
}

/// `None` when the PR is up to date with its base (or the figure is unknown).
pub fn behind_label(pr: Option<&TicketPr>) -> Option<String> {
    let pr = pr.filter(|p| !closed(p))?;
    match pr.behind_by {
        Some(n) if n > 0 => Some(format!(
            "En retard de {n} commit{}",
            super::util::plural(n as usize)
        )),
        _ if pr.merge_state_status.as_deref() == Some("behind") => {
            Some("En retard sur la base".into())
        }
        _ => None,
    }
}

/// PR of the header: the ticket PR route first, else the flow's.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PrFacts {
    pub number: Option<u64>,
    pub url: Option<String>,
    pub repo: String,
    /// `repo` + `number` known and the PR still open: « Mettre à jour la branche » is offered.
    pub updatable: bool,
}

pub fn pr_facts(pr: Option<&TicketPr>, flow: Option<&IssueFlow>) -> PrFacts {
    let fp = flow.and_then(|f| f.pr.as_ref());
    let number = pr.and_then(|p| p.number).or_else(|| fp.map(|p| p.number));
    let url = pr
        .and_then(|p| p.url.clone())
        .or_else(|| fp.and_then(|p| p.url.clone()));
    let repo = pr
        .and_then(|p| p.repo.clone())
        .or_else(|| fp.and_then(|p| p.repository.clone()))
        .unwrap_or_default();
    let open = !pr.is_some_and(closed);
    PrFacts {
        updatable: number.is_some() && !repo.is_empty() && open,
        number,
        url,
        repo,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(f: impl FnOnce(&mut TicketPr)) -> TicketPr {
        let mut p = TicketPr {
            number: Some(4),
            state: Some("open".into()),
            ..Default::default()
        };
        f(&mut p);
        p
    }

    #[test]
    fn conflicts_in_red_from_mergeable_or_merge_state() {
        let a = open(|p| p.mergeable = Some("conflicting".into()));
        let b = open(|p| p.merge_state_status = Some("dirty".into()));
        for p in [a, b] {
            let m = merge_badge(Some(&p)).unwrap();
            assert_eq!((m.label, m.tone), ("Conflits", Tone::Danger));
        }
    }

    #[test]
    fn mergeable_and_unknown_while_computing() {
        let m = merge_badge(Some(&open(|p| p.mergeable = Some("mergeable".into())))).unwrap();
        assert_eq!((m.label, m.tone), ("Mergeable", Tone::Ok));
        let u = open(|p| p.mergeable = Some("unknown".into()));
        assert_eq!(merge_badge(Some(&u)).unwrap().label, "Inconnu / en calcul");
        assert_eq!(
            merge_badge(Some(&open(|_| {}))).unwrap().label,
            "Inconnu / en calcul"
        );
    }

    #[test]
    fn nothing_for_merged_closed_or_no_pr() {
        let p = open(|p| {
            p.state = Some("merged".into());
            p.mergeable = Some("conflicting".into());
        });
        assert!(merge_badge(Some(&p)).is_none() && merge_badge(None).is_none());
        assert!(behind_label(Some(&p)).is_none());
    }

    #[test]
    fn behind_the_base() {
        assert_eq!(
            behind_label(Some(&open(|p| p.behind_by = Some(3)))).unwrap(),
            "En retard de 3 commits"
        );
        assert_eq!(
            behind_label(Some(&open(|p| p.behind_by = Some(1)))).unwrap(),
            "En retard de 1 commit"
        );
        let b = open(|p| p.merge_state_status = Some("behind".into()));
        assert_eq!(behind_label(Some(&b)).unwrap(), "En retard sur la base");
        let ok = open(|p| {
            p.behind_by = Some(0);
            p.merge_state_status = Some("clean".into());
        });
        assert!(behind_label(Some(&ok)).is_none());
    }

    #[test]
    fn facts_fall_back_on_the_flow_pr() {
        let flow: IssueFlow =
            serde_json::from_str(r#"{"pr":{"number":9,"url":"https://x/9","repository":"o/r"}}"#)
                .unwrap();
        let f = pr_facts(None, Some(&flow));
        assert_eq!(
            (f.number, f.repo.as_str(), f.updatable),
            (Some(9), "o/r", true)
        );
        let merged = open(|p| p.state = Some("merged".into()));
        assert!(!pr_facts(Some(&merged), Some(&flow)).updatable);
        assert!(!pr_facts(None, None).updatable);
    }
}
