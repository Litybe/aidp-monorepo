use std::fs;
use std::path::PathBuf;

use aidp_api_types::{
    DiffAlert, DiffAlertKind, DiffFile, DiffHunk, DiffLine, DiffLineKind, ForkSessionResponse,
    HermesCronJob, LaunchDefaults, ModelChoice, RewindMode, RewindResponse, SessionActivity,
    SessionBackground, SessionCheckpoint, SessionCheckpointsResponse, SessionCi, SessionElement,
    SessionElementKind, SessionFileList, SessionGit, SessionPr, SessionPrChecks,
    SessionSearchFacet, SessionSearchFacets, SessionSearchGroup, SessionSearchHit,
    SessionSearchResponse, SessionSearchRole, SessionSubagent, SetModeResponse, StructuredDiff,
    SubscriptionQuota, SubscriptionWindow, UnityConsoleEntry, UnityConsoleLevel,
    UnityConsoleResponse, UpdateState, UpdateStatus, UpdateWhen, UsageLevel,
};
use ts_rs::{Config, TS};

const UPDATE_ENV: &str = "AIDP_UPDATE_TS";

fn generated_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../aidp-studio/src/api/generated")
}

fn check<T: TS + 'static>() {
    let path = generated_dir().join(format!("{}.ts", T::name(&Config::default())));
    let expected = T::export_to_string(&Config::default())
        .unwrap()
        .replace("\r\n", "\n");
    if std::env::var_os(UPDATE_ENV).is_some() {
        fs::create_dir_all(generated_dir()).unwrap();
        fs::write(&path, &expected).unwrap();
    }
    let committed = fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert_eq!(
        committed,
        expected,
        "{} is stale: run `{UPDATE_ENV}=1 cargo test -p aidp-api-types --features ts` and commit src/aidp-studio/src/api/generated",
        path.display()
    );
}

#[test]
fn generated_studio_types_are_up_to_date() {
    check::<UsageLevel>();
    check::<SubscriptionWindow>();
    check::<SubscriptionQuota>();
    check::<SessionSubagent>();
    check::<SessionBackground>();
    check::<SessionActivity>();
    check::<SessionPrChecks>();
    check::<SessionPr>();
    check::<SessionCi>();
    check::<SessionGit>();
    check::<ModelChoice>();
    check::<LaunchDefaults>();
    check::<DiffLineKind>();
    check::<DiffLine>();
    check::<DiffHunk>();
    check::<DiffAlertKind>();
    check::<DiffAlert>();
    check::<DiffFile>();
    check::<StructuredDiff>();
    check::<SessionSearchRole>();
    check::<SessionSearchHit>();
    check::<SessionSearchGroup>();
    check::<SessionSearchFacet>();
    check::<SessionSearchFacets>();
    check::<SessionSearchResponse>();
    check::<SessionFileList>();
    check::<UnityConsoleLevel>();
    check::<UnityConsoleEntry>();
    check::<UnityConsoleResponse>();
    check::<RewindMode>();
    check::<SessionCheckpoint>();
    check::<SessionCheckpointsResponse>();
    check::<RewindResponse>();
    check::<ForkSessionResponse>();
    check::<SetModeResponse>();
    check::<UpdateState>();
    check::<UpdateWhen>();
    check::<UpdateStatus>();
    check::<SessionElementKind>();
    check::<SessionElement>();
    check::<HermesCronJob>();
}
