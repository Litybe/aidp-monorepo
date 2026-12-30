use aidp_testkit::check_generated_ts;
use aidp_unity::inspect::{
    AnimDetail, AnimEvent, AnimFloatCurve, AnimFrame, AnimSummary, AnimatorCondition,
    AnimatorDetail, AnimatorIssue, AnimatorIssueKind, AnimatorLayer, AnimatorMode, AnimatorParam,
    AnimatorParamKind, AnimatorState, AnimatorSummary, AnimatorTransition, AudioClip, BuildReport,
    BuildResponse, BuildSceneEntry, CategoryWeight, FolderWeight, HealthIssue, HealthSummary,
    HeavyAsset, IssueKind, LastBuildSummary, LdtkEntityDef, LdtkLayerDef, LdtkLevelSummary,
    LdtkMap, PaletteColor, PaletteMode, PaletteReport, PaletteSource, PaletteSummary,
    PrefabComponent, PrefabDetail, PrefabField, PrefabFieldKind, PrefabFieldPatch, PrefabGizmo2D,
    PrefabGizmoKind, PrefabNode, PrefabOverride, PrefabPatchResult, PrefabSummary,
    ProfilerSnapshot, Rect, SceneSummary, ScenesReport, ScriptableColumn, ScriptableColumnKind,
    ScriptableRow, ScriptableTable, ScriptableTypeSummary, Severity, SortingLayer, SpriteInfo,
    SpritePalette, SpriteRef, TagManager, UnityAssetDeps, UnityHealthReport,
};
use aidp_unity::models::enums::{CiRunState, CiTestStatus};
use aidp_unity::models::{
    CiCurrentTest, CiPlatformProgress, CiRunView, CiTestProgress, CiTestsReport,
};
use ts_rs::{Config, TS};

fn check<T: TS + 'static>() {
    // JSON numbers: every size and count here stays far below 2^53.
    let config = Config::default().with_large_int("number");
    check_generated_ts(&T::name(&config), &T::export_to_string(&config).unwrap());
}

#[test]
fn ts_bindings_of_the_inspect_reports_are_up_to_date() {
    check::<AnimDetail>();
    check::<AnimEvent>();
    check::<AnimFloatCurve>();
    check::<AnimFrame>();
    check::<AnimSummary>();
    check::<AnimatorCondition>();
    check::<AnimatorDetail>();
    check::<AnimatorIssue>();
    check::<AnimatorIssueKind>();
    check::<AnimatorLayer>();
    check::<AnimatorMode>();
    check::<AnimatorParam>();
    check::<AnimatorParamKind>();
    check::<AnimatorState>();
    check::<AnimatorSummary>();
    check::<AnimatorTransition>();
    check::<AudioClip>();
    check::<BuildReport>();
    check::<BuildResponse>();
    check::<BuildSceneEntry>();
    check::<CategoryWeight>();
    check::<FolderWeight>();
    check::<HealthIssue>();
    check::<HealthSummary>();
    check::<HeavyAsset>();
    check::<IssueKind>();
    check::<LastBuildSummary>();
    check::<LdtkEntityDef>();
    check::<LdtkLayerDef>();
    check::<LdtkLevelSummary>();
    check::<LdtkMap>();
    check::<PaletteColor>();
    check::<PaletteMode>();
    check::<PaletteReport>();
    check::<PaletteSource>();
    check::<PaletteSummary>();
    check::<PrefabComponent>();
    check::<PrefabDetail>();
    check::<PrefabField>();
    check::<PrefabFieldKind>();
    check::<PrefabFieldPatch>();
    check::<PrefabGizmo2D>();
    check::<PrefabGizmoKind>();
    check::<PrefabNode>();
    check::<PrefabOverride>();
    check::<PrefabPatchResult>();
    check::<PrefabSummary>();
    check::<ProfilerSnapshot>();
    check::<Rect>();
    check::<SceneSummary>();
    check::<ScenesReport>();
    check::<ScriptableColumn>();
    check::<ScriptableColumnKind>();
    check::<ScriptableRow>();
    check::<ScriptableTable>();
    check::<ScriptableTypeSummary>();
    check::<Severity>();
    check::<SortingLayer>();
    check::<SpriteInfo>();
    check::<SpritePalette>();
    check::<SpriteRef>();
    check::<TagManager>();
    check::<UnityAssetDeps>();
    check::<UnityHealthReport>();
}

#[test]
fn ts_bindings_of_the_ci_test_progress_are_up_to_date() {
    check::<CiCurrentTest>();
    check::<CiPlatformProgress>();
    check::<CiRunState>();
    check::<CiRunView>();
    check::<CiTestProgress>();
    check::<CiTestStatus>();
    check::<CiTestsReport>();
}
