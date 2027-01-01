use super::*;
use crate::model::{Autopilot, IssueType, Priority, Source, Status};
use crate::models::blocker_link::BlockerLink;
use crate::models::enums::issue_state::IssueState;
use crate::models::github_meta::GithubMeta;
use crate::models::milestone::Milestone;
use chrono::TimeZone;

#[test]
fn round_trip_full_note() {
    let created = Utc.with_ymd_and_hms(2026, 9, 10, 8, 12, 0).unwrap();
    let updated = Utc.with_ymd_and_hms(2026, 9, 10, 9, 40, 0).unwrap();

    let ticket = Ticket {
        key: "GH-5677".to_string(),
        source: Source::Github,
        r#type: IssueType::Story,
        summary: "Ajouter le motif de blocage dans l'alerte".to_string(),
        status: Status::Todo,
        priority: Priority::High,
        priority_rank: 2,
        service: "PixelHood".to_string(),
        template: Some("dev-unity".to_string()),
        track: Some(crate::models::track::Track::Standard),
        route: Some("code".to_string()),
        flow: Some("game-code".to_string()),
        labels: vec!["dev".to_string(), "aidp:ready".to_string()],
        components: Vec::new(),
        epic: None,
        assignee: Some("Alexis Vuk".to_string()),
        milestone: Some(Milestone {
            title: "RM-1".to_string(),
            number: Some(3),
            due_on: Some(created),
        }),
        created,
        updated,
        github: Some(GithubMeta {
            repo: "Litybe/PixelHood".to_string(),
            number: 5677,
            url: "https://github.com/Litybe/PixelHood/issues/5677".to_string(),
            state: IssueState::Open,
            synced_at: Some(updated),
            blocked_by: vec![BlockerLink {
                key: "GH-12".to_string(),
                state: IssueState::Closed,
            }],
            base_branch: None,
            parent: None,
        }),
        autopilot: Autopilot {
            attempts: 0,
            queued_at: None,
            started_at: None,
            session_id: None,
            run_id: None,
            branch: None,
            pr: None,
            blocked_reason: None,
            manual_priority: None,
            adopted: false,
            ..Autopilot::default()
        },
        tags: vec![
            "aidp/ticket".to_string(),
            "aidp/ticket/todo".to_string(),
            "service/PixelHood".to_string(),
            "source/github".to_string(),
        ],
    };

    let body = "# GH-5677 - Ajouter le motif de blocage dans l'alerte\n\n\
         ## 🎯 Objectif\n\
         Ajouter le motif.\n\n\
         ## 🔧 Impacts techniques\n\
         RAS.\n\n\
         ## ✅ Critères d'acceptation\n\
         - Le motif est visible.\n\n\
         ## Notes locales\n\
         (préservé à chaque synchronisation)\n"
        .to_string();

    let text = render(&ticket, &body, &serde_yaml::Mapping::new());

    assert!(text.starts_with("---\naidp: ticket\n"));
    assert!(text.contains("created: 2026-09-10T08:12:00Z"));
    assert!(text.contains("updated: 2026-09-10T09:40:00Z"));
    assert!(text.contains("synced_at: 2026-09-10T09:40:00Z"));

    let parsed = parse(&text).expect("a fully populated note round trips");
    assert_eq!(parsed.ticket, ticket);
    assert_eq!(parsed.body, body);
    assert!(parsed.extra.is_empty());
}

#[test]
fn round_trip_minimal_note() {
    let note = concat!(
        "---\n",
        "aidp: ticket\n",
        "key: LOC-8\n",
        "source: local\n",
        "type: Task\n",
        "summary: \"Minimal ticket\"\n",
        "status: todo\n",
        "priority: Medium\n",
        "service: aidp-viewer\n",
        "created: 2026-09-10T08:12:00Z\n",
        "updated: 2026-09-10T08:12:00Z\n",
        "---\n",
        "# LOC-8 - Minimal ticket\n",
    );

    let parsed = parse(note).expect("a note with only the mandatory keys parses");
    let t = &parsed.ticket;
    assert_eq!(t.key, "LOC-8");
    assert_eq!(t.source, Source::Local);
    assert_eq!(t.r#type, IssueType::Task);
    assert_eq!(t.summary, "Minimal ticket");
    assert_eq!(t.status, Status::Todo);
    assert_eq!(t.priority, Priority::Medium);
    assert_eq!(t.service, "aidp-viewer");

    // Every absent optional/derived field takes its serde default.
    assert_eq!(t.priority_rank, 0);
    assert_eq!(t.template, None);
    assert_eq!(t.track, None);
    assert!(t.labels.is_empty());
    assert!(t.components.is_empty());
    assert_eq!(t.epic, None);
    assert_eq!(t.assignee, None);
    assert_eq!(t.github, None);
    assert_eq!(t.route, None);
    assert_eq!(t.flow, None);
    assert_eq!(t.milestone, None);
    assert_eq!(t.autopilot, Autopilot::default());
    assert!(t.tags.is_empty());
    assert!(parsed.extra.is_empty());

    // The now fully-explicit rendered frontmatter still round-trips.
    let rendered = render(&parsed.ticket, &parsed.body, &parsed.extra);
    let reparsed = parse(&rendered).expect("re-parses");
    assert_eq!(reparsed.ticket, parsed.ticket);
    assert_eq!(reparsed.body, parsed.body);
}

#[test]
fn unknown_frontmatter_keys_preserved() {
    let note = concat!(
        "---\n",
        "aidp: ticket\n",
        "key: LOC-6\n",
        "source: local\n",
        "type: Task\n",
        "summary: \"Unknown keys ticket\"\n",
        "status: todo\n",
        "priority: Medium\n",
        "service: aidp-viewer\n",
        "created: 2026-09-10T08:12:00Z\n",
        "updated: 2026-09-10T08:12:00Z\n",
        "custom_key: 42\n",
        "custom_nested:\n",
        "  a: 1\n",
        "  b:\n",
        "    - 2\n",
        "    - 3\n",
        "---\n",
        "Body.\n",
    );

    let parsed = parse(note).expect("unknown frontmatter keys must not fail parsing");

    let custom_key = parsed
        .extra
        .get("custom_key")
        .expect("custom_key is preserved in extra");
    assert_eq!(custom_key, &serde_yaml::Value::from(42));

    let nested = parsed
        .extra
        .get("custom_nested")
        .expect("custom_nested is preserved in extra")
        .as_mapping()
        .expect("custom_nested is still a mapping");
    assert_eq!(nested.get("a"), Some(&serde_yaml::Value::from(1)));
    let b = nested
        .get("b")
        .expect("nested list preserved")
        .as_sequence()
        .expect("still a sequence");
    assert_eq!(b.len(), 2);

    // A save (render) must still carry the unknown keys afterwards.
    let rendered = render(&parsed.ticket, &parsed.body, &parsed.extra);
    let reparsed = parse(&rendered).expect("re-parses");
    assert!(reparsed.extra.contains_key("custom_key"));
    assert!(reparsed.extra.contains_key("custom_nested"));
    assert_eq!(
        reparsed.extra.get("custom_key"),
        parsed.extra.get("custom_key")
    );
}

#[test]
fn parse_accepts_an_unquoted_numeric_priority() {
    // Before `Priority`'s `Deserialize` accepted an unquoted YAML integer,
    // this exact frontmatter failed with "failed to deserialize ticket
    // fields from frontmatter: invalid type: integer `1`, expected a
    // string", and `store::collect_notes` silently dropped the whole
    // ticket from every listing with a single stderr line. This pins the
    // fix at the layer a hand-edited note actually goes through.
    let note = concat!(
        "---\n",
        "aidp: ticket\n",
        "key: LOC-11\n",
        "source: local\n",
        "type: Task\n",
        "summary: \"Unquoted priority ticket\"\n",
        "status: todo\n",
        "priority: 1\n",
        "service: aidp-viewer\n",
        "created: 2026-09-10T08:12:00Z\n",
        "updated: 2026-09-10T08:12:00Z\n",
        "---\n",
        "Body.\n",
    );

    let parsed = parse(note).expect("an unquoted numeric priority must parse");
    assert_eq!(parsed.ticket.priority, Priority::Highest);
}

#[test]
fn notes_locales_preserved_byte_exact() {
    let body = "# LOC-7 - Whitespace ticket\n\n\
         ## Objectif\n\
         Do the thing.\n\n\
         ## Notes locales\n\
         - kept a trailing space   \n\
         \tindented with a tab\n\
         \n\
         \n\
         End of notes.\n";
    let note = format!(
        "---\naidp: ticket\nkey: LOC-7\nsource: local\ntype: Task\n\
         summary: \"Whitespace ticket\"\nstatus: todo\npriority: Medium\n\
         service: aidp-viewer\ncreated: 2026-09-10T08:12:00Z\n\
         updated: 2026-09-10T08:12:00Z\n---\n{body}"
    );

    let parsed = parse(&note).expect("parses");
    assert_eq!(
        parsed.body, body,
        "the body must survive parse byte-for-byte"
    );

    let rendered = render(&parsed.ticket, &parsed.body, &parsed.extra);
    let reparsed = parse(&rendered).expect("re-parses");
    assert_eq!(
        reparsed.body, body,
        "the body must survive a render round-trip byte-for-byte"
    );
}

#[test]
fn crlf_body_normalised_to_lf() {
    let note = "---\r\naidp: ticket\r\nkey: LOC-1\r\nsource: local\r\ntype: Task\r\n\
         summary: \"CRLF ticket\"\r\nstatus: todo\r\npriority: Medium\r\n\
         service: aidp-viewer\r\ncreated: 2026-09-10T08:12:00Z\r\n\
         updated: 2026-09-10T08:12:00Z\r\n---\r\n\
         # LOC-1 - CRLF ticket\r\n\r\nSome body line.\r\n\r\n## Notes locales\r\n";

    let parsed = parse(note).expect("a CRLF note parses");
    assert!(
        !parsed.body.contains('\r'),
        "body must not contain CR after ingestion: {:?}",
        parsed.body
    );
    assert_eq!(
        parsed.body,
        "# LOC-1 - CRLF ticket\n\nSome body line.\n\n## Notes locales\n"
    );

    // normalise_body also folds a lone CR (old Mac-style endings), not just CRLF.
    assert_eq!(normalise_body("a\rb\r\nc"), "a\nb\nc");
}

#[test]
fn bom_stripped_on_ingest_and_never_written() {
    let note = "\u{feff}---\naidp: ticket\nkey: LOC-2\nsource: local\ntype: Task\n\
         summary: \"BOM ticket\"\nstatus: todo\npriority: Low\n\
         service: aidp-viewer\ncreated: 2026-09-10T08:12:00Z\n\
         updated: 2026-09-10T08:12:00Z\n---\nBody.\n"
        .to_string();

    let parsed = parse(&note).expect("a leading BOM must be stripped, not fail parsing");
    assert_eq!(parsed.ticket.key, "LOC-2");

    let rendered = render(&parsed.ticket, &parsed.body, &parsed.extra);
    assert!(
        !rendered.starts_with('\u{feff}'),
        "render must never emit a BOM"
    );
    assert!(
        !rendered.contains('\u{feff}'),
        "render must never emit a BOM anywhere"
    );
}

#[test]
fn rejects_note_that_is_not_aidp_ticket() {
    let wrong_marker = "---\naidp: something-else\nkey: LOC-3\n---\nBody.\n";
    let err = parse(wrong_marker).unwrap_err();
    assert!(
        err.to_string().contains("ticket"),
        "error should mention the expected `aidp: ticket` marker: {err}"
    );

    let missing_marker = "---\nkey: LOC-4\nsource: local\n---\nBody.\n";
    let err = parse(missing_marker).unwrap_err();
    assert!(
        err.to_string().contains("aidp"),
        "error should mention the missing `aidp` key: {err}"
    );
}

#[test]
fn parse_refuses_a_traversing_key_in_frontmatter() {
    let note = concat!(
        "---\n",
        "aidp: ticket\n",
        "key: \"../../escaped\"\n",
        "source: local\n",
        "type: Task\n",
        "summary: \"Poisoned key\"\n",
        "status: todo\n",
        "priority: Medium\n",
        "service: aidp-viewer\n",
        "created: 2026-09-10T08:12:00Z\n",
        "updated: 2026-09-10T08:12:00Z\n",
        "---\n",
        "Body.\n",
    );

    let err = parse(note).unwrap_err();
    assert!(
        err.to_string().contains("key"),
        "error should name the offending field: {err}"
    );
}

#[test]
fn parse_refuses_a_key_carrying_wikilink_breakout_characters() {
    // The review's payload would otherwise be interpolated unescaped by
    // a wikilink renderer and break out
    // of the `[[...]]` wikilink. Quoted in the YAML so the frontmatter
    // itself stays valid — the point is that `safe_name::check` refuses
    // it, not that YAML chokes on it.
    let key_note = concat!(
        "---\n",
        "aidp: ticket\n",
        "key: \"Z]] **bold** [[W\"\n",
        "source: local\n",
        "type: Task\n",
        "summary: \"Poisoned key\"\n",
        "status: todo\n",
        "priority: Medium\n",
        "service: aidp-viewer\n",
        "created: 2026-09-10T08:12:00Z\n",
        "updated: 2026-09-10T08:12:00Z\n",
        "---\n",
        "Body.\n",
    );

    let err = parse(key_note).unwrap_err();
    assert!(
        err.to_string().contains("key"),
        "error should name the offending field: {err}"
    );

    let service_note = concat!(
        "---\n",
        "aidp: ticket\n",
        "key: LOC-12\n",
        "source: local\n",
        "type: Task\n",
        "summary: \"Poisoned service\"\n",
        "status: todo\n",
        "priority: Medium\n",
        "service: \"Z]] **bold** [[W\"\n",
        "created: 2026-09-10T08:12:00Z\n",
        "updated: 2026-09-10T08:12:00Z\n",
        "---\n",
        "Body.\n",
    );

    let err = parse(service_note).unwrap_err();
    assert!(
        err.to_string().contains("service"),
        "error should name the offending field: {err}"
    );
}

#[test]
fn parse_refuses_a_traversing_service_in_frontmatter() {
    let note = concat!(
        "---\n",
        "aidp: ticket\n",
        "key: LOC-9\n",
        "source: local\n",
        "type: Task\n",
        "summary: \"Poisoned service\"\n",
        "status: todo\n",
        "priority: Medium\n",
        "service: \"../..\"\n",
        "created: 2026-09-10T08:12:00Z\n",
        "updated: 2026-09-10T08:12:00Z\n",
        "---\n",
        "Body.\n",
    );

    let err = parse(note).unwrap_err();
    assert!(
        err.to_string().contains("service"),
        "error should name the offending field: {err}"
    );
}

#[test]
fn body_with_a_yaml_fence_is_not_mistaken_for_frontmatter() {
    let note = concat!(
        "---\n",
        "aidp: ticket\n",
        "key: LOC-5\n",
        "source: local\n",
        "type: Task\n",
        "summary: \"Fence ticket\"\n",
        "status: todo\n",
        "priority: Medium\n",
        "service: aidp-viewer\n",
        "created: 2026-09-10T08:12:00Z\n",
        "updated: 2026-09-10T08:12:00Z\n",
        "---\n",
        "# LOC-5 - Fence ticket\n",
        "\n",
        "Example frontmatter for another tool:\n",
        "\n",
        "```yaml\n",
        "---\n",
        "not: frontmatter\n",
        "---\n",
        "```\n",
        "\n",
        "## Notes locales\n",
    );

    let parsed = parse(note).expect("the real frontmatter is the first --- ... --- block only");
    assert_eq!(parsed.ticket.key, "LOC-5");
    assert!(
        parsed
            .body
            .contains("```yaml\n---\nnot: frontmatter\n---\n```"),
        "the body's own --- fence must survive untouched: {:?}",
        parsed.body
    );
}

/// A field added to [`Ticket`] must be set here, and then listed in `KNOWN_KEYS`.
#[test]
fn every_ticket_field_is_a_known_frontmatter_key() {
    let now = Utc.with_ymd_and_hms(2026, 9, 10, 8, 12, 0).unwrap();
    let ticket = Ticket {
        key: "GH-1".to_string(),
        source: Source::Github,
        r#type: IssueType::Task,
        summary: "s".to_string(),
        status: Status::Todo,
        priority: Priority::Medium,
        priority_rank: 3,
        service: "svc".to_string(),
        template: Some("t".to_string()),
        track: Some(crate::models::track::Track::Standard),
        route: Some("r".to_string()),
        flow: Some("f".to_string()),
        labels: Vec::new(),
        components: Vec::new(),
        epic: Some("e".to_string()),
        assignee: Some("a".to_string()),
        milestone: Some(Milestone {
            title: "m".to_string(),
            number: None,
            due_on: None,
        }),
        created: now,
        updated: now,
        github: Some(GithubMeta {
            repo: "o/r".to_string(),
            number: 1,
            url: String::new(),
            state: IssueState::Open,
            synced_at: None,
            blocked_by: Vec::new(),
            base_branch: None,
            parent: None,
        }),
        autopilot: Autopilot::default(),
        tags: Vec::new(),
    };
    let serde_yaml::Value::Mapping(fields) = serde_yaml::to_value(&ticket).unwrap() else {
        panic!("a ticket serializes as a mapping");
    };
    let mut written: Vec<&str> = fields.keys().filter_map(|key| key.as_str()).collect();
    let mut known = KNOWN_KEYS.to_vec();
    written.sort_unstable();
    known.sort_unstable();
    assert_eq!(written, known);
}

#[test]
fn a_refused_note_names_its_reason_as_a_variant() {
    let error = parse("---\ntitle: x\n---\nbody\n").unwrap_err();
    assert!(matches!(
        error.downcast_ref::<crate::models::enums::note_error::NoteError>(),
        Some(crate::models::enums::note_error::NoteError::MissingMarker)
    ));
}
