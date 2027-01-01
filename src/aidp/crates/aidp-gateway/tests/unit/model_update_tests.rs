use super::*;
use aidp_testkit::TempWorkspace;

const PROPOSAL_FIXTURE: &str = include_str!("../fixtures/model_update/proposal.json");

fn sample_proposal(status: ModelUpdateStatus, message: Option<&str>) -> ModelUpdateProposal {
    let mut proposal: ModelUpdateProposal = serde_json::from_str(PROPOSAL_FIXTURE).unwrap();
    proposal.status = status;
    proposal.message = message.map(str::to_string);
    proposal
}

#[test]
fn inbox_entry_only_for_active_statuses() {
    let pending = sample_proposal(ModelUpdateStatus::Pending, None);
    let entry = inbox_entry(&pending).expect("pending entry");
    assert_eq!(entry.kind, InboxKind::ModelUpdate);
    assert_eq!(entry.action, InboxAction::Decide);
    assert_eq!(entry.fingerprint.as_deref(), Some("prop-1"));
    assert_eq!(entry.urgency, PROPOSAL_URGENCY);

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
    assert_eq!(load_proposal(ws.path()), Ok(None));
    let proposal = sample_proposal(ModelUpdateStatus::Pending, None);
    save_proposal(ws.path(), &proposal).unwrap();
    assert_eq!(load_proposal(ws.path()), Ok(Some(proposal)));
}

#[test]
fn load_proposal_reports_corrupt_json() {
    let ws = TempWorkspace::new("model-update-corrupt");
    std::fs::write(proposal_path(ws.path()), "{not json").unwrap();
    assert!(load_proposal(ws.path()).is_err());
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

#[test]
fn a_failed_proposal_that_cannot_be_saved_is_logged_with_its_path() {
    let ws = TempWorkspace::new("model-update-unsaved");
    let applying = sample_proposal(ModelUpdateStatus::Applying, None);
    save_proposal(ws.path(), &applying).unwrap();
    let logs = TempWorkspace::new("model-update-unsaved-logs");
    let log = logs.child("log");
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(Arc::new(std::fs::File::create(&log).unwrap()))
        .finish();
    let locked = [proposal_path(ws.path()), ws.path().to_path_buf()].map(|path| {
        let writable = std::fs::metadata(&path).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        std::fs::set_permissions(&path, read_only).unwrap();
        (path, writable)
    });

    tracing::subscriber::with_default(subscriber, || recover_interrupted(ws.path()));

    for (path, writable) in locked.into_iter().rev() {
        std::fs::set_permissions(path, writable).unwrap();
    }
    let written = std::fs::read_to_string(&log).unwrap();
    assert!(
        written.contains("failed to save model update proposal"),
        "{written}"
    );
    assert!(written.contains(PROPOSAL_FILE_NAME), "{written}");
    assert_eq!(load_proposal(ws.path()), Ok(Some(applying)));
}
