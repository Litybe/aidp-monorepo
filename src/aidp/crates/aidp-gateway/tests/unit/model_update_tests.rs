use super::*;
use crate::models::model_update_change::ModelUpdateChange;
use crate::models::model_update_codename::ModelUpdateCodename;
use crate::models::model_update_price::ModelUpdatePrice;
use aidp_testkit::TempWorkspace;

fn sample_proposal(status: ModelUpdateStatus, message: Option<&str>) -> ModelUpdateProposal {
    ModelUpdateProposal {
        id: "abc123".to_string(),
        created_at: "2026-12-21T10:00:00Z".to_string(),
        updated_at: "2026-12-21T11:00:00Z".to_string(),
        status,
        message: message.map(str::to_string),
        changes: vec![ModelUpdateChange {
            old: "claude-sonnet-5-6".to_string(),
            new: "claude-sonnet-5-7".to_string(),
            provider: "anthropic".to_string(),
            old_price: Some(ModelUpdatePrice {
                input: 2.0,
                output: 10.0,
            }),
            new_price: Some(ModelUpdatePrice {
                input: 2.5,
                output: 12.0,
            }),
            release_date: Some("2026-12-25".to_string()),
        }],
        codenames: vec![ModelUpdateCodename {
            id: "gemini-4-hydrogen".to_string(),
            series: "hydrogen".to_string(),
            provider: "antigravity".to_string(),
            price: Some(ModelUpdatePrice {
                input: 1.5,
                output: 7.5,
            }),
            release_date: Some("2026-12-21".to_string()),
            replaceable: vec!["gemini-4-neon-medium".to_string()],
        }],
    }
}

#[test]
fn inbox_entry_only_for_active_statuses() {
    let pending = sample_proposal(ModelUpdateStatus::Pending, None);
    let entry = inbox_entry(&pending).expect("pending entry");
    assert_eq!(entry.kind, InboxKind::ModelUpdate.as_str());
    assert_eq!(entry.action, InboxAction::Decide.as_str());
    assert_eq!(entry.fingerprint.as_deref(), Some("abc123"));
    assert_eq!(entry.urgency, INBOX_URGENCY);

    let applying = sample_proposal(ModelUpdateStatus::Applying, None);
    assert_eq!(
        inbox_entry(&applying).unwrap().detail.as_deref(),
        Some(APPLYING_DETAIL)
    );

    let failed = sample_proposal(ModelUpdateStatus::Failed, Some("boom"));
    assert_eq!(
        inbox_entry(&failed).unwrap().detail.as_deref(),
        Some("boom")
    );

    assert!(inbox_entry(&sample_proposal(ModelUpdateStatus::Applied, None)).is_none());
    assert!(inbox_entry(&sample_proposal(ModelUpdateStatus::Ignored, None)).is_none());
}

#[test]
fn validate_map_allows_only_declared_codename_and_replaceable_id() {
    let proposal = sample_proposal(ModelUpdateStatus::Pending, None);
    let mut valid = BTreeMap::new();
    valid.insert(
        "gemini-4-neon-medium".to_string(),
        "gemini-4-hydrogen".to_string(),
    );
    assert!(validate_map(&proposal, &valid).is_ok());

    let mut bad_old = BTreeMap::new();
    bad_old.insert("arbitrary-id".to_string(), "gemini-4-hydrogen".to_string());
    assert_eq!(
        validate_map(&proposal, &bad_old),
        Err(ModelUpdateError::InvalidMap)
    );

    let mut bad_new = BTreeMap::new();
    bad_new.insert(
        "gemini-4-neon-medium".to_string(),
        "arbitrary-new".to_string(),
    );
    assert_eq!(
        validate_map(&proposal, &bad_new),
        Err(ModelUpdateError::InvalidMap)
    );
}

#[test]
fn save_and_load_proposal_round_trip() {
    let ws = TempWorkspace::new("model-update-roundtrip");
    let proposal = sample_proposal(ModelUpdateStatus::Pending, None);
    save_proposal(ws.path(), &proposal).unwrap();
    assert_eq!(load_proposal(ws.path()), Some(proposal));
}

#[test]
fn build_args_uses_only_fixed_verbs_and_validated_map_pairs() {
    let script = Path::new("model_bump.py");
    let mut map = BTreeMap::new();
    map.insert(
        "gemini-4-neon-medium".to_string(),
        "gemini-4-hydrogen".to_string(),
    );
    assert_eq!(
        build_args(script, ModelUpdateDecision::Apply, &map),
        vec![
            "model_bump.py",
            APPLY_ARG,
            MAP_FLAG,
            "gemini-4-neon-medium=gemini-4-hydrogen",
        ]
    );
    assert_eq!(
        build_args(script, ModelUpdateDecision::Ignore, &map),
        vec!["model_bump.py", IGNORE_ARG]
    );
}
