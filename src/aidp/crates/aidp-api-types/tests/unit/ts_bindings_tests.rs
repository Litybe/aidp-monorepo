use aidp_api_types::{
    DiffAlert, DiffAlertKind, DiffFile, DiffHunk, DiffLine, DiffLineKind, ForkSessionResponse,
    HermesCronJob, LaunchDefaults, ModelChoice, RewindMode, RewindResponse, SessionActivity,
    SessionBackground, SessionCheckpoint, SessionCheckpointsResponse, SessionCi, SessionElement,
    SessionElementKind, SessionFileList, SessionGit, SessionPr, SessionPrChecks,
    SessionSearchFacet, SessionSearchFacets, SessionSearchGroup, SessionSearchHit,
    SessionSearchResponse, SessionSearchRole, SessionSubagent, SetModeResponse, StructuredDiff,
    SubagentUsage, SubscriptionQuota, SubscriptionWindow, UnityConsoleEntry, UnityConsoleLevel,
    UnityConsoleResponse, UpdateState, UpdateStatus, UpdateWhen, UsageLevel,
};
use aidp_testkit::check_generated_ts;
use ts_rs::{Config, TS};

fn check<T: TS + 'static>() {
    let config = Config::default();
    check_generated_ts(&T::name(&config), &T::export_to_string(&config).unwrap());
}

#[test]
fn generated_studio_types_are_up_to_date() {
    check::<UsageLevel>();
    check::<SubscriptionWindow>();
    check::<SubscriptionQuota>();
    check::<SessionSubagent>();
    check::<SubagentUsage>();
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
