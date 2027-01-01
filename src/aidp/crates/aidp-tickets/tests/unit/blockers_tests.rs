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
    let body = "Contexte.\n\nDépend de #12 et #14.\nBlocked by Litybe/aidp#3\nbloquée par #12\n";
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
