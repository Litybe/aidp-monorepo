//! Pure blocker logic: which linked issues still block a ticket, which issues
//! a body names as blockers, and whether a ticket sits in a blocker cycle.

use crate::models::blocker_link::BlockerLink;
use crate::models::constants::github::{
    BLOCKER_SENTENCE_PATTERN, ISSUE_REFERENCE_PATTERN, VALID_REGEX,
};
use crate::models::enums::issue_state::IssueState;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};

/// One issue a body names as a blocker: `repo` is `None` for a bare `#12` (the same repository).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct BodyReference {
    pub repo: Option<String>,
    pub number: u64,
}

/// Keys of the blockers that are still open.
pub fn open(blocked_by: &[BlockerLink]) -> Vec<String> {
    blocked_by
        .iter()
        .filter(|blocker| blocker.state == IssueState::Open)
        .map(|blocker| blocker.key.clone())
        .collect()
}

/// The issues a body declares as blockers: every `#n` or `owner/name#n` that follows
/// « Dépend de », « Depends on », « Blocked by » or « Bloqué par » on the same line,
/// in order of appearance, without duplicates.
pub fn body_references(body: &str) -> Vec<BodyReference> {
    let sentence = Regex::new(BLOCKER_SENTENCE_PATTERN).expect(VALID_REGEX);
    let reference = Regex::new(ISSUE_REFERENCE_PATTERN).expect(VALID_REGEX);
    let mut found: Vec<BodyReference> = Vec::new();
    for line in body.lines() {
        let Some(start) = sentence.find(line) else {
            continue;
        };
        for capture in reference.captures_iter(&line[start.end()..]) {
            let Some(number) = capture.get(2).and_then(|m| m.as_str().parse::<u64>().ok()) else {
                continue;
            };
            let candidate = BodyReference {
                repo: capture.get(1).map(|m| m.as_str().to_string()),
                number,
            };
            if !found.contains(&candidate) {
                found.push(candidate);
            }
        }
    }
    found
}

/// True when `key` reaches itself through the open blocker edges of `graph`.
pub fn in_cycle(key: &str, graph: &BTreeMap<String, Vec<String>>) -> bool {
    let mut visited: BTreeSet<&str> = BTreeSet::new();
    let mut stack: Vec<&str> = graph
        .get(key)
        .map(|next| next.iter().map(String::as_str).collect())
        .unwrap_or_default();
    while let Some(current) = stack.pop() {
        if current == key {
            return true;
        }
        if !visited.insert(current) {
            continue;
        }
        if let Some(next) = graph.get(current) {
            stack.extend(next.iter().map(String::as_str));
        }
    }
    false
}

/// Every key of `graph` that [`in_cycle`] reports, computed once (iterative Tarjan components).
pub fn cyclic_keys(graph: &BTreeMap<String, Vec<String>>) -> BTreeSet<String> {
    let mut index_of: BTreeMap<&str, usize> = BTreeMap::new();
    let mut low: BTreeMap<&str, usize> = BTreeMap::new();
    let mut on_stack: BTreeSet<&str> = BTreeSet::new();
    let mut component_stack: Vec<&str> = Vec::new();
    let mut cyclic = BTreeSet::new();
    for root in graph.keys() {
        if index_of.contains_key(root.as_str()) {
            continue;
        }
        let mut work: Vec<(&str, usize)> = vec![(root.as_str(), 0)];
        while let Some((node, child)) = work.pop() {
            if child == 0 {
                let next_index = index_of.len();
                index_of.insert(node, next_index);
                low.insert(node, next_index);
                component_stack.push(node);
                on_stack.insert(node);
            }
            let edges = graph.get(node).map(Vec::as_slice).unwrap_or_default();
            if let Some(target) = edges.get(child).map(String::as_str) {
                work.push((node, child + 1));
                if !index_of.contains_key(target) {
                    work.push((target, 0));
                } else if on_stack.contains(target) {
                    let lowered = low[node].min(index_of[target]);
                    low.insert(node, lowered);
                }
                continue;
            }
            if low[node] == index_of[node] {
                let mut members = Vec::new();
                while let Some(member) = component_stack.pop() {
                    on_stack.remove(member);
                    members.push(member);
                    if member == node {
                        break;
                    }
                }
                let self_loop = edges.iter().any(|edge| edge == node);
                if members.len() > 1 || self_loop {
                    cyclic.extend(members.into_iter().map(str::to_string));
                }
            }
            if let Some((parent, _)) = work.last() {
                let lowered = low[parent].min(low[node]);
                low.insert(parent, lowered);
            }
        }
    }
    cyclic
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(repo: Option<&str>, number: u64) -> BodyReference {
        BodyReference {
            repo: repo.map(str::to_string),
            number,
        }
    }

    #[test]
    fn cyclic_keys_equal_in_cycle_for_every_key() {
        let mut graph: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (from, to) in [
            ("a", vec!["b"]),
            ("b", vec!["c"]),
            ("c", vec!["a", "d"]),
            ("t", vec!["a"]),
            ("s", vec!["s"]),
            ("d", vec![]),
        ] {
            graph.insert(
                from.to_string(),
                to.into_iter().map(str::to_string).collect(),
            );
        }
        let cyclic = cyclic_keys(&graph);
        for key in ["a", "b", "c", "d", "t", "s", "missing"] {
            assert_eq!(cyclic.contains(key), in_cycle(key, &graph), "{key}");
        }
        assert_eq!(
            cyclic.into_iter().collect::<Vec<_>>(),
            vec!["a", "b", "c", "s"]
        );
    }

    #[test]
    fn french_and_english_sentences_name_blockers() {
        let body =
            "Contexte.\n\nDépend de #12 et #14.\nBlocked by Litybe/aidp#3\nbloquée par #12\n";
        assert_eq!(
            body_references(body),
            vec![
                reference(None, 12),
                reference(None, 14),
                reference(Some("Litybe/aidp"), 3)
            ]
        );
    }

    #[test]
    fn depends_on_is_case_insensitive_and_a_bare_reference_is_ignored() {
        let body = "Voir #7 pour le contexte.\n- DEPENDS ON #8\n- depend de #9\n";
        assert_eq!(
            body_references(body),
            vec![reference(None, 8), reference(None, 9)]
        );
    }

    #[test]
    fn only_open_blockers_block() {
        let links = vec![
            BlockerLink {
                key: "GH-1".to_string(),
                state: IssueState::Open,
            },
            BlockerLink {
                key: "GH-2".to_string(),
                state: IssueState::Closed,
            },
        ];
        assert_eq!(open(&links), vec!["GH-1".to_string()]);
    }
}
