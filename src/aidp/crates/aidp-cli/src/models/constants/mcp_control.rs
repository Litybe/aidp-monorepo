//! Names, routes, limits and texts of the `aidp mcp control` server.

use crate::models::tool_spec::ToolSpec;

pub const SERVER_NAME: &str = "aidp-control";
pub const TOOL_HEALTH: &str = "aidp_health";
pub const TOOL_UPDATE_STATUS: &str = "aidp_update_status";
pub const TOOL_UPDATE_APPLY: &str = "aidp_update_apply";
pub const TOOL_SESSIONS_LIST: &str = "aidp_sessions_list";
pub const TOOL_SESSION_GET: &str = "aidp_session_get";
pub const TOOL_SESSION_START: &str = "aidp_session_start";
pub const TOOL_SESSION_SEND: &str = "aidp_session_send";
pub const TOOL_RUNS_LIST: &str = "aidp_runs_list";
pub const TOOL_RUN_GET: &str = "aidp_run_get";
pub const TOOL_TICKETS_LIST: &str = "aidp_tickets_list";
pub const TOOL_FLOWS_LIST: &str = "aidp_flows_list";
pub const TOOL_DIAGNOSTICS: &str = "aidp_diagnostics";
pub const TOOL_UNITY_HEALTH: &str = "unity_health";
pub const TOOL_UNITY_ASSET_DEPS: &str = "unity_asset_deps";
pub const TOOL_UNITY_SPRITES: &str = "unity_sprites";
pub const TOOL_UNITY_AUDIO: &str = "unity_audio";
pub const TOOL_UNITY_PREFABS: &str = "unity_prefabs";
pub const TOOL_UNITY_PREFAB_INSPECT: &str = "unity_prefab_inspect";
pub const TOOL_UNITY_PREFAB_PATCH: &str = "unity_prefab_patch";
pub const TOOL_UNITY_ANIMS: &str = "unity_anims";
pub const TOOL_UNITY_ANIM_INSPECT: &str = "unity_anim_inspect";
pub const TOOL_UNITY_ANIMATORS: &str = "unity_animators";
pub const TOOL_UNITY_ANIMATOR_INSPECT: &str = "unity_animator_inspect";
pub const TOOL_UNITY_SCRIPTABLES: &str = "unity_scriptables";
pub const TOOL_UNITY_SCRIPTABLE_TABLE: &str = "unity_scriptable_table";
pub const TOOL_UNITY_SCRIPTABLE_PATCH: &str = "unity_scriptable_patch";
pub const TOOL_UNITY_SCENES: &str = "unity_scenes";
pub const TOOL_UNITY_PALETTE: &str = "unity_palette";
pub const TOOL_UNITY_BUILD: &str = "unity_build";
pub const TOOL_UNITY_PROFILER_RECORD: &str = "unity_profiler_record";
pub const UNKNOWN_TOOL: &str = "unknown tool";

pub const METHOD_GET: &str = "GET";
pub const METHOD_POST: &str = "POST";
pub const HEALTH_PATH: &str = "/api/health";
pub const UPDATE_PATH: &str = "/api/update";
pub const UPDATE_APPLY_PATH: &str = "/api/update/apply";
pub const SESSIONS_PATH: &str = "/api/sessions";
pub const PROJECTS_PATH: &str = "/api/projects";
pub const RUNS_PATH: &str = "/api/runs";
pub const TICKETS_PATH: &str = "/api/tickets";
pub const FLOWS_PATH: &str = "/api/flows";
pub const DIAGNOSTICS_PATH: &str = "/api/diagnostics";
pub const UNITY_HEALTH_PATH: &str = "/api/unity/health";
pub const UNITY_DEPS_PATH: &str = "/api/unity/deps";
pub const UNITY_SPRITES_PATH: &str = "/api/unity/sprites";
pub const UNITY_AUDIO_PATH: &str = "/api/unity/audio";
pub const UNITY_PREFABS_PATH: &str = "/api/unity/prefabs";
pub const UNITY_PREFAB_PATH: &str = "/api/unity/prefab";
pub const UNITY_PREFAB_PATCH_PATH: &str = "/api/unity/prefab/patch";
pub const UNITY_ANIMS_PATH: &str = "/api/unity/anims";
pub const UNITY_ANIM_PATH: &str = "/api/unity/anim";
pub const UNITY_ANIMATORS_PATH: &str = "/api/unity/animators";
pub const UNITY_ANIMATOR_PATH: &str = "/api/unity/animator";
pub const UNITY_SCRIPTABLES_PATH: &str = "/api/unity/scriptables";
pub const UNITY_SCRIPTABLE_TABLE_PATH: &str = "/api/unity/scriptables/table";
pub const UNITY_SCRIPTABLE_PATCH_PATH: &str = "/api/unity/scriptable/patch";
pub const UNITY_SCENES_PATH: &str = "/api/unity/scenes";
pub const UNITY_PALETTE_PATH: &str = "/api/unity/palette";
pub const UNITY_BUILD_PATH: &str = "/api/unity/build";
pub const UNITY_PROFILER_SNAPSHOT_PATH: &str = "/api/unity/profiler/snapshot";
pub const EVENTS_SEGMENT: &str = "events";
pub const REPLY_SEGMENT: &str = "reply";
pub const ENGINE_PROMPT: &str = "prompt";
pub const WHEN_VALUES: [&str; 2] = ["idle", "now"];

pub const DEFAULT_LIMIT: usize = 20;
pub const MAX_LIMIT: usize = 200;
pub const EVENTS_TAIL: usize = 20;
pub const MAX_TEXT_CHARS: usize = 24_000;
pub const MAX_ERROR_BYTES: u64 = 4096;
pub const MAX_REPLY_BYTES: u64 = 16 * 1024 * 1024;
pub const READ_TIMEOUT_SECS: u64 = 30;
pub const CONNECT_TIMEOUT_MS: u64 = 1000;
pub const TRUNCATED_MARKER: &str = "\n... [truncated, ";
pub const ENTRIES_KEY: &str = "entries";

const SCHEMA_NONE: &str = r#"{"type":"object","properties":{},"additionalProperties":false}"#;
const SCHEMA_LIMIT_STATUS: &str = r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":200,"description":"Maximum entries returned (default 20)."},"status":{"type":"string","description":"Keep only this status."}},"additionalProperties":false}"#;
const SCHEMA_TICKETS: &str = r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":200,"description":"Maximum entries returned (default 20)."},"state":{"type":"string","description":"Ticket status to keep, for example ready, in-progress, done."}},"additionalProperties":false}"#;
const SCHEMA_LIMIT: &str = r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":200,"description":"Maximum entries returned (default 20)."}},"additionalProperties":false}"#;
const SCHEMA_ID: &str = r#"{"type":"object","properties":{"id":{"type":"string","description":"The identifier."}},"required":["id"],"additionalProperties":false}"#;
const SCHEMA_UPDATE_APPLY: &str = r#"{"type":"object","properties":{"when":{"type":"string","enum":["idle","now"],"description":"idle: apply once no session runs; now: apply immediately."}},"required":["when"],"additionalProperties":false}"#;
const SCHEMA_SESSION_START: &str = r#"{"type":"object","properties":{"cwd":{"type":"string","description":"Checkout path of a project registered in AIDP."},"prompt":{"type":"string","description":"The first message of the session."},"provider":{"type":"string","description":"Agent provider id; the daemon default when omitted."},"model":{"type":"string","description":"Model id; the provider default when omitted."}},"required":["cwd","prompt"],"additionalProperties":false}"#;
const SCHEMA_SESSION_SEND: &str = r#"{"type":"object","properties":{"id":{"type":"string","description":"Session id."},"prompt":{"type":"string","description":"The follow-up message."}},"required":["id","prompt"],"additionalProperties":false}"#;
const SCHEMA_UNITY_PROJECT: &str = r#"{"type":"object","properties":{"project":{"type":"string","description":"Project id or name; optional when only one project is registered."}},"additionalProperties":false}"#;
const SCHEMA_UNITY_PREFAB_PATCH: &str = r#"{"type":"object","properties":{"project":{"type":"string","description":"Project id or name; optional when only one project is registered."},"path":{"type":"string","description":"Prefab path, for example Assets/Prefab/Player.prefab."},"patches":{"type":"array","description":"Field edits applied as a surgical text patch.","items":{"type":"object","properties":{"file_id":{"type":"string","description":"fileID of the block (GameObject, component or PrefabInstance)."},"property_path":{"type":"string","description":"Top-level field such as m_Name, a vector axis such as m_LocalPosition.x, or an override path on a PrefabInstance."},"value":{"type":"string","description":"New value as text."}},"required":["file_id","property_path","value"],"additionalProperties":false}},"dry_run":{"type":"boolean","description":"Only return the diff, write nothing (default false)."}},"required":["path","patches"],"additionalProperties":false}"#;
const SCHEMA_UNITY_SCRIPT: &str = r#"{"type":"object","properties":{"project":{"type":"string","description":"Project id or name; optional when only one project is registered."},"script":{"type":"string","description":"Script GUID or script class name of the ScriptableObject type."}},"required":["script"],"additionalProperties":false}"#;
const SCHEMA_UNITY_SCRIPTABLE_PATCH: &str = r#"{"type":"object","properties":{"project":{"type":"string","description":"Project id or name; optional when only one project is registered."},"path":{"type":"string","description":"Asset path, for example Assets/Data/Quest.asset."},"patches":{"type":"array","description":"Field edits applied as a surgical text patch.","items":{"type":"object","properties":{"file_id":{"type":"string","description":"fileID of the MonoBehaviour block."},"property_path":{"type":"string","description":"Top-level scalar field name."},"value":{"type":"string","description":"New value as text."}},"required":["file_id","property_path","value"],"additionalProperties":false}},"dry_run":{"type":"boolean","description":"Only return the diff, write nothing (default false)."}},"required":["path","patches"],"additionalProperties":false}"#;
const SCHEMA_UNITY_DEPS: &str = r#"{"type":"object","properties":{"project":{"type":"string","description":"Project id or name; optional when only one project is registered."},"path":{"type":"string","description":"Asset path under the project, for example Assets/Art/hero.png."}},"required":["path"],"additionalProperties":false}"#;

const SCHEMA_UNITY_PALETTE: &str = r#"{"type":"object","properties":{"project":{"type":"string","description":"Project id or name; optional when only one project is registered."},"palette":{"type":"string","description":"Canonical colors as #rrggbb separated by commas; omit to extract the palette from the sprites."},"palette_file":{"type":"string","description":"Palette file (.gpl, .hex, .pal) relative to the project, for example Assets/Art/db32.gpl."},"tolerance":{"type":"integer","minimum":0,"maximum":255,"description":"RGB distance still counted as on-palette (default 0)."}},"additionalProperties":false}"#;
const SCHEMA_UNITY_PROFILER_RECORD: &str = r#"{"type":"object","properties":{"project":{"type":"string","description":"Project id or name; optional when only one project is registered."},"label":{"type":"string","description":"Name of the reading, for example before-lights."},"frame_time_ms":{"type":"number","minimum":0,"description":"Frame time in milliseconds."},"gc_alloc_kb":{"type":"number","minimum":0,"description":"GC allocations per frame in KB."},"fps":{"type":"number","minimum":0},"memory_mb":{"type":"number","minimum":0},"draw_calls":{"type":"integer","minimum":0}},"required":["frame_time_ms","gc_alloc_kb"],"additionalProperties":false}"#;

pub const TOOLS: [ToolSpec; 30] = [
    ToolSpec {
        name: TOOL_HEALTH,
        description: "Liveness of the AIDP daemon: ok, version, startedAt and uptime.",
        schema: SCHEMA_NONE,
    },
    ToolSpec {
        name: TOOL_UPDATE_STATUS,
        description: "AIDP update status: current and latest version, state (idle, downloading, downloaded, pending, applying, error), pending apply time and whether the daemon is idle.",
        schema: SCHEMA_NONE,
    },
    ToolSpec {
        name: TOOL_UPDATE_APPLY,
        description: "Ask the launcher to apply an already downloaded update, when the daemon is idle or immediately. Interrupts running work when `now`. Fails with 409 when no verified package exists.",
        schema: SCHEMA_UPDATE_APPLY,
    },
    ToolSpec {
        name: TOOL_SESSIONS_LIST,
        description: "List agent sessions, newest first, with their status, project, provider and cost.",
        schema: SCHEMA_LIMIT_STATUS,
    },
    ToolSpec {
        name: TOOL_SESSION_GET,
        description: "One session: its record and its most recent events (the tail only).",
        schema: SCHEMA_ID,
    },
    ToolSpec {
        name: TOOL_SESSION_START,
        description: "Start an autonomous agent session with a prompt in the registered project whose checkout is `cwd`. Returns the new session record.",
        schema: SCHEMA_SESSION_START,
    },
    ToolSpec {
        name: TOOL_SESSION_SEND,
        description: "Send a follow-up message to a running session.",
        schema: SCHEMA_SESSION_SEND,
    },
    ToolSpec {
        name: TOOL_RUNS_LIST,
        description: "List native pipeline runs with their status and stages.",
        schema: SCHEMA_LIMIT,
    },
    ToolSpec {
        name: TOOL_RUN_GET,
        description: "One native pipeline run: status, stages, current gate, assumptions.",
        schema: SCHEMA_ID,
    },
    ToolSpec {
        name: TOOL_TICKETS_LIST,
        description: "List tickets in dequeue order, without done or cancelled ones unless `state` names them.",
        schema: SCHEMA_TICKETS,
    },
    ToolSpec {
        name: TOOL_FLOWS_LIST,
        description: "List flow runs (ticket key, flow, current step, status).",
        schema: SCHEMA_LIMIT,
    },
    ToolSpec {
        name: TOOL_DIAGNOSTICS,
        description: "One-shot rollup of the daemon health: disk, sessions, queue and configuration problems.",
        schema: SCHEMA_NONE,
    },
    ToolSpec {
        name: TOOL_UNITY_HEALTH,
        description: "Static health report of a Unity project's Assets: missing scripts, broken GUIDs, pixel-art and audio import problems, unused assets.",
        schema: SCHEMA_UNITY_PROJECT,
    },
    ToolSpec {
        name: TOOL_UNITY_ASSET_DEPS,
        description: "GUID dependencies of one Unity asset: what it references and what references it.",
        schema: SCHEMA_UNITY_DEPS,
    },
    ToolSpec {
        name: TOOL_UNITY_SPRITES,
        description: "Sprites and textures of a Unity project with import settings and normal map links.",
        schema: SCHEMA_UNITY_PROJECT,
    },
    ToolSpec {
        name: TOOL_UNITY_AUDIO,
        description: "Audio clips of a Unity project with import settings, references and warnings.",
        schema: SCHEMA_UNITY_PROJECT,
    },
    ToolSpec {
        name: TOOL_UNITY_PREFABS,
        description: "Prefabs of a Unity project with component counts, variant and missing script flags.",
        schema: SCHEMA_UNITY_PROJECT,
    },
    ToolSpec {
        name: TOOL_UNITY_PREFAB_INSPECT,
        description: "One prefab: GameObject hierarchy, components with editable fields, variant overrides and 2D gizmos.",
        schema: SCHEMA_UNITY_DEPS,
    },
    ToolSpec {
        name: TOOL_UNITY_PREFAB_PATCH,
        description: "Edit prefab fields by fileID as a surgical YAML text patch; dry_run returns the diff only.",
        schema: SCHEMA_UNITY_PREFAB_PATCH,
    },
    ToolSpec {
        name: TOOL_UNITY_ANIMS,
        description: "Animation clips of a Unity project with frame, event and collider curve counts.",
        schema: SCHEMA_UNITY_PROJECT,
    },
    ToolSpec {
        name: TOOL_UNITY_ANIM_INSPECT,
        description: "One animation clip: frames resolved to spritesheet rects, events and animated collider curves.",
        schema: SCHEMA_UNITY_DEPS,
    },
    ToolSpec {
        name: TOOL_UNITY_ANIMATORS,
        description: "Animator controllers of a Unity project with state, parameter, orphan state and missing motion counts.",
        schema: SCHEMA_UNITY_PROJECT,
    },
    ToolSpec {
        name: TOOL_UNITY_ANIMATOR_INSPECT,
        description: "One animator controller: parameters, layers, states with motion clips, transitions with conditions and issues.",
        schema: SCHEMA_UNITY_DEPS,
    },
    ToolSpec {
        name: TOOL_UNITY_SCRIPTABLES,
        description: "ScriptableObject types of a Unity project (.asset grouped by script) with counts, folders and anomaly counts.",
        schema: SCHEMA_UNITY_PROJECT,
    },
    ToolSpec {
        name: TOOL_UNITY_SCRIPTABLE_TABLE,
        description: "Data table of one ScriptableObject type: columns, rows with field values and anomalies.",
        schema: SCHEMA_UNITY_SCRIPT,
    },
    ToolSpec {
        name: TOOL_UNITY_SCRIPTABLE_PATCH,
        description: "Edit ScriptableObject .asset fields by fileID as a surgical YAML text patch; dry_run returns the diff only.",
        schema: SCHEMA_UNITY_SCRIPTABLE_PATCH,
    },
    ToolSpec {
        name: TOOL_UNITY_SCENES,
        description: "Sorting layers, scenes (renderers, Light2D count, missing scripts) and LDtk maps with levels.",
        schema: SCHEMA_UNITY_PROJECT,
    },
    ToolSpec {
        name: TOOL_UNITY_PALETTE,
        description: "Palette and pixel-art guard: partial alpha pixels, off-palette pixels per sprite, dominant colors and detected palette files.",
        schema: SCHEMA_UNITY_PALETTE,
    },
    ToolSpec {
        name: TOOL_UNITY_BUILD,
        description: "Asset footprint of Assets/ (categories, folders, heaviest assets, unused bytes), build scenes, Unity version, LastBuild.buildreport status and stored profiler snapshots.",
        schema: SCHEMA_UNITY_PROJECT,
    },
    ToolSpec {
        name: TOOL_UNITY_PROFILER_RECORD,
        description: "Record one profiler reading (frame time ms, GC alloc KB, optional fps, memory, draw calls) for the project trend graph.",
        schema: SCHEMA_UNITY_PROFILER_RECORD,
    },
];
