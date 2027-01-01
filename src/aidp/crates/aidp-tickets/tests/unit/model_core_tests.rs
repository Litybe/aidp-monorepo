use super::*;

fn sample_ticket() -> Ticket {
    let now = Utc::now();
    Ticket {
        key: "LOC-1".to_string(),
        source: Source::Local,
        r#type: IssueType::Task,
        summary: "Sample ticket".to_string(),
        status: Status::Todo,
        priority: Priority::Medium,
        priority_rank: 0,
        service: "aidp-viewer".to_string(),
        template: None,
        track: None,
        route: None,
        flow: None,
        labels: Vec::new(),
        components: Vec::new(),
        epic: None,
        assignee: None,
        milestone: None,
        created: now,
        updated: now,
        github: None,
        autopilot: Autopilot::default(),
        tags: Vec::new(),
    }
}

#[test]
fn status_kebab_case_round_trip() {
    let cases = [
        (Status::Todo, "\"todo\""),
        (Status::Queued, "\"queued\""),
        (Status::InProgress, "\"in-progress\""),
        (Status::InReview, "\"in-review\""),
        (Status::Done, "\"done\""),
        (Status::Blocked, "\"blocked\""),
        (Status::Cancelled, "\"cancelled\""),
    ];
    for (status, expected_json) in cases {
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, expected_json, "serialising {status:?}");
        let back: Status = serde_json::from_str(&json).unwrap();
        assert_eq!(back, status);
    }
}

#[test]
fn transition_matrix_legal_and_illegal() {
    use Status::*;

    // One legal edge per source state, taken straight from the matrix.
    assert!(Status::can_transition(Todo, Queued, Actor::Cli));
    assert!(Status::can_transition(
        Queued,
        InProgress,
        Actor::Dispatcher
    ));
    assert!(Status::can_transition(
        InProgress,
        InReview,
        Actor::Dispatcher
    ));
    assert!(Status::can_transition(InReview, Done, Actor::Sync));
    assert!(Status::can_transition(Blocked, Todo, Actor::Human));
    assert!(Status::can_transition(Done, Todo, Actor::Cli));
    assert!(Status::can_transition(Cancelled, Todo, Actor::Human));

    // No self-edges, for any state.
    for s in [Todo, Queued, InProgress, InReview, Done, Blocked, Cancelled] {
        assert!(
            !Status::can_transition(s, s, Actor::Cli),
            "{s:?} -> {s:?} must be illegal"
        );
    }

    // Edges absent from the matrix.
    assert!(!Status::can_transition(Todo, Done, Actor::Cli));
    assert!(!Status::can_transition(InReview, Queued, Actor::Cli));
    assert!(!Status::can_transition(Done, Blocked, Actor::Cli));
    assert!(!Status::can_transition(Cancelled, Done, Actor::Cli));
    assert!(!Status::can_transition(Cancelled, Blocked, Actor::Cli));
}

#[test]
fn human_needs_force_to_leave_in_progress() {
    let refused = guard(Status::InProgress, Status::Done, Actor::Human, false).unwrap_err();
    let msg = refused.to_string();
    assert!(msg.contains("force"), "message should mention force: {msg}");
    assert!(msg.contains("in-progress"));
    assert!(
        refused
            .downcast_ref::<aidp_core::domain_error::DomainError>()
            .is_some(),
        "the --force refusal must downcast to DomainError, got: {refused:?}"
    );

    assert!(guard(Status::InProgress, Status::Done, Actor::Human, true).is_ok());

    // Non-human actors are not subject to the force rule.
    assert!(guard(Status::InProgress, Status::Done, Actor::Dispatcher, false).is_ok());

    // An illegal transition is refused regardless of actor or force.
    let illegal = guard(Status::Todo, Status::Done, Actor::Human, true).unwrap_err();
    assert!(illegal.to_string().contains("not a legal transition"));
}

#[test]
fn retry_is_in_progress_to_todo() {
    // The lot's retry transition: in-progress -> todo. The dispatcher is
    // not subject to the human/force rule, so a retry never needs it.
    assert!(Status::can_transition(
        Status::InProgress,
        Status::Todo,
        Actor::Dispatcher
    ));
    assert!(guard(Status::InProgress, Status::Todo, Actor::Dispatcher, false).is_ok());

    let mut autopilot = Autopilot {
        attempts: 0,
        ..Default::default()
    };
    autopilot.attempts += 1;
    autopilot.blocked_reason = Some("failed".to_string());
    assert_eq!(autopilot.attempts, 1);
    assert_eq!(autopilot.blocked_reason.as_deref(), Some("failed"));
}

#[test]
fn priority_parse_tolerant() {
    for s in ["High", "high", "P2", "p2", "2"] {
        assert_eq!(
            s.parse::<Priority>().unwrap(),
            Priority::High,
            "parsing {s:?}"
        );
    }
    assert_eq!("1".parse::<Priority>().unwrap(), Priority::Highest);
    assert_eq!("p5".parse::<Priority>().unwrap(), Priority::Lowest);
    assert!("6".parse::<Priority>().is_err());
    assert!("urgent".parse::<Priority>().is_err());
}

#[test]
fn issue_type_parse_tolerant() {
    for s in ["Bug", "bug", "BUG", "bUg"] {
        assert_eq!(
            s.parse::<IssueType>().unwrap(),
            IssueType::Bug,
            "parsing {s:?}"
        );
    }
    assert_eq!("story".parse::<IssueType>().unwrap(), IssueType::Story);
    assert!("epic".parse::<IssueType>().is_err());
}

#[test]
fn derived_tags_and_priority_rank() {
    let mut t = sample_ticket();
    t.priority = Priority::High;
    t.status = Status::InProgress;
    t.service = "cheat-alerts-service".to_string();
    t.source = Source::Github;

    t.recompute_derived();

    assert_eq!(t.priority_rank, 2);
    assert_eq!(
        t.tags,
        vec![
            "aidp/ticket".to_string(),
            "aidp/ticket/in-progress".to_string(),
            "service/cheat-alerts-service".to_string(),
            "source/github".to_string(),
        ]
    );
}

#[test]
fn priority_deserializes_case_insensitively() {
    let base = match serde_yaml::to_value(sample_ticket()).unwrap() {
        serde_yaml::Value::Mapping(m) => m,
        _ => unreachable!("Ticket always serialises to a YAML mapping"),
    };

    for s in ["high", "HIGH", "High"] {
        let mut mapping = base.clone();
        mapping.insert(
            serde_yaml::Value::String("priority".to_string()),
            serde_yaml::Value::String(s.to_string()),
        );
        let parsed: Ticket = serde_yaml::from_value(serde_yaml::Value::Mapping(mapping))
            .unwrap_or_else(|e| {
                panic!("a ticket with `priority: {s}` must still deserialize: {e}")
            });
        assert_eq!(parsed.priority, Priority::High, "priority {s:?}");
    }
}

#[test]
fn priority_deserializes_an_unquoted_yaml_integer() {
    let base = match serde_yaml::to_value(sample_ticket()).unwrap() {
        serde_yaml::Value::Mapping(m) => m,
        _ => unreachable!("Ticket always serialises to a YAML mapping"),
    };

    let with_priority = |value: serde_yaml::Value| -> anyhow::Result<Ticket> {
        let mut mapping = base.clone();
        mapping.insert(serde_yaml::Value::String("priority".to_string()), value);
        serde_yaml::from_value(serde_yaml::Value::Mapping(mapping)).map_err(Into::into)
    };

    // An unquoted YAML integer — `Value::Number`, not `Value::String` —
    // is what a hand-edited `priority: 1` actually deserializes to.
    let parsed = with_priority(serde_yaml::Value::Number(1.into()))
        .unwrap_or_else(|e| panic!("`priority: 1` (unquoted) must still deserialize: {e}"));
    assert_eq!(parsed.priority, Priority::Highest);

    let parsed = with_priority(serde_yaml::Value::Number(5.into()))
        .unwrap_or_else(|e| panic!("`priority: 5` (unquoted) must still deserialize: {e}"));
    assert_eq!(parsed.priority, Priority::Lowest);

    // The quoted form keeps working too.
    let parsed = with_priority(serde_yaml::Value::String("1".to_string()))
        .unwrap_or_else(|e| panic!("`priority: \"1\"` (quoted) must still deserialize: {e}"));
    assert_eq!(parsed.priority, Priority::Highest);

    // Out of range still fails.
    assert!(
        with_priority(serde_yaml::Value::Number(9.into())).is_err(),
        "priority `9` is out of the 1..5 range and must be refused"
    );
}

#[test]
fn issue_type_deserializes_case_insensitively() {
    let base = match serde_yaml::to_value(sample_ticket()).unwrap() {
        serde_yaml::Value::Mapping(m) => m,
        _ => unreachable!("Ticket always serialises to a YAML mapping"),
    };

    for s in ["bug", "BUG", "Bug"] {
        let mut mapping = base.clone();
        mapping.insert(
            serde_yaml::Value::String("type".to_string()),
            serde_yaml::Value::String(s.to_string()),
        );
        let parsed: Ticket = serde_yaml::from_value(serde_yaml::Value::Mapping(mapping))
            .unwrap_or_else(|e| panic!("a ticket with `type: {s}` must still deserialize: {e}"));
        assert_eq!(parsed.r#type, IssueType::Bug, "type {s:?}");
    }
}

#[test]
fn issue_type_refuses_an_unquoted_integer() {
    // Unlike `Priority`, `IssueType` advertises no numeric shorthand —
    // this pins the deliberate asymmetry so a future reader does not
    // "fix" it by giving `IssueType` the same Visitor as `Priority`.
    let base = match serde_yaml::to_value(sample_ticket()).unwrap() {
        serde_yaml::Value::Mapping(m) => m,
        _ => unreachable!("Ticket always serialises to a YAML mapping"),
    };

    let mut mapping = base;
    mapping.insert(
        serde_yaml::Value::String("type".to_string()),
        serde_yaml::Value::Number(1.into()),
    );
    let result: Result<Ticket, _> = serde_yaml::from_value(serde_yaml::Value::Mapping(mapping));
    assert!(
        result.is_err(),
        "`type: 1` (unquoted) has no numeric shorthand and must still be refused"
    );
}

#[test]
fn priority_as_str_matches_the_serde_wire_form() {
    for p in [
        Priority::Highest,
        Priority::High,
        Priority::Medium,
        Priority::Low,
        Priority::Lowest,
    ] {
        let yaml = serde_yaml::to_string(&p).unwrap();
        assert_eq!(yaml.trim(), p.as_str(), "serialising {p:?}");
    }
}

#[test]
fn autopilot_defaults_when_fields_absent() {
    // An explicit empty object.
    let from_empty: Autopilot = serde_json::from_str("{}").unwrap();
    assert_eq!(from_empty, Autopilot::default());

    // An absent `autopilot` key entirely, on the containing struct.
    #[derive(Debug, Deserialize)]
    struct Wrapper {
        #[serde(default)]
        autopilot: Autopilot,
    }
    let wrapper: Wrapper = serde_json::from_str("{}").unwrap();
    assert_eq!(wrapper.autopilot, Autopilot::default());
}

#[test]
fn an_unknown_word_is_a_variant_in_the_error() {
    let error = "later".parse::<Status>().unwrap_err();
    assert!(matches!(
        error.downcast_ref::<crate::models::enums::word_error::WordError>(),
        Some(crate::models::enums::word_error::WordError::Status(word)) if word == "later"
    ));
}
