use serde::Serialize;

aidp_util::string_enum! {
    /// A tool of the `aidp mcp control` server, by the name a client calls.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    pub enum ControlTool {
        Health = "aidp_health",
        UpdateStatus = "aidp_update_status",
        UpdateApply = "aidp_update_apply",
        SessionsList = "aidp_sessions_list",
        SessionGet = "aidp_session_get",
        SessionStart = "aidp_session_start",
        SessionSend = "aidp_session_send",
        RunsList = "aidp_runs_list",
        RunGet = "aidp_run_get",
        TicketsList = "aidp_tickets_list",
        FlowsList = "aidp_flows_list",
        Diagnostics = "aidp_diagnostics",
        UnityHealth = "unity_health",
        UnityAssetDeps = "unity_asset_deps",
        UnitySprites = "unity_sprites",
        UnityAudio = "unity_audio",
        UnityPrefabs = "unity_prefabs",
        UnityPrefabInspect = "unity_prefab_inspect",
        UnityPrefabPatch = "unity_prefab_patch",
        UnityAnims = "unity_anims",
        UnityAnimInspect = "unity_anim_inspect",
        UnityAnimators = "unity_animators",
        UnityAnimatorInspect = "unity_animator_inspect",
        UnityScriptables = "unity_scriptables",
        UnityScriptableTable = "unity_scriptable_table",
        UnityScriptablePatch = "unity_scriptable_patch",
        UnityScenes = "unity_scenes",
        UnityPalette = "unity_palette",
        UnityBuild = "unity_build",
        UnityProfilerRecord = "unity_profiler_record",
    }
}
