//! The `aidp unity` subcommand tree.

use crate::args::common::{PatchArgs, ProjectDir};
use aidp_unity::models::constants::cli_values::{MODE_BATCH, PLATFORM_ALL};
use aidp_unity::models::constants::ready::DEFAULT_READY_TIMEOUT_SECONDS;
use aidp_unity::models::constants::report::{DEFAULT_MAX_FLAKY_RERUNS, DEFAULT_TIMEOUT_SECONDS};
use aidp_unity::models::constants::sync::{DEFAULT_BASE_BRANCH, DEFAULT_REFRESH_TIMEOUT_SECONDS};
use aidp_unity::{TestMode, TestPlatform};
use clap::{ArgAction, Subcommand};
use std::path::PathBuf;

#[derive(Subcommand, Debug)]
pub enum UnityOp {
    /// Run the Unity tests and write `unity-tests-<platform>.json` into `--out`. Prints the JSON summary; exit 1 when a test fails or Unity cannot run.
    Test {
        /// `batch` starts Unity in batchmode; `editor` uses the editor already open on the project.
        #[arg(long, value_parser = clap::value_parser!(TestMode), default_value = MODE_BATCH)]
        mode: TestMode,
        /// `EditMode`, `PlayMode` or `all`.
        #[arg(long, value_parser = clap::value_parser!(TestPlatform), default_value = PLATFORM_ALL)]
        platform: TestPlatform,
        #[command(flatten)]
        project: ProjectDir,
        /// Unity executable (batch mode); the installed editor when omitted.
        #[arg(long, value_name = "PATH")]
        editor: Option<PathBuf>,
        /// Folder receiving the result files.
        #[arg(long, value_name = "DIR")]
        out: PathBuf,
        /// File listing the tests known to fail, one full name per line.
        #[arg(long = "known-failures", value_name = "FILE")]
        known_failures: Option<PathBuf>,
        /// Run only these full test names (repeatable).
        #[arg(long, value_name = "NAME", num_args = 1.., action = ArgAction::Append)]
        filter: Vec<String>,
        /// Seconds to wait for one Unity run.
        #[arg(long, value_name = "SECONDS", default_value_t = DEFAULT_TIMEOUT_SECONDS)]
        timeout: u64,
        /// Targeted reruns of the few failing tests, to tell flaky from broken.
        #[arg(long = "max-flaky-reruns", value_name = "N", default_value_t = DEFAULT_MAX_FLAKY_RERUNS)]
        max_flaky_reruns: u32,
    },
    /// Make the editor ready: sync the branch, open the editor when closed, refresh the compile. Prints the JSON report; exit 1 when blocked.
    Ready {
        #[command(flatten)]
        project: ProjectDir,
        /// Branch the checkout must sit on, fast-forwarded to `origin/<branch>`.
        #[arg(long, value_name = "REF")]
        branch: Option<String>,
        /// Unity executable used to open a closed editor.
        #[arg(long, value_name = "PATH")]
        editor: Option<PathBuf>,
        /// Never open the editor: a closed one is reported blocked.
        #[arg(long = "no-open")]
        no_open: bool,
        /// Seconds to wait for the editor and for the compile.
        #[arg(long, value_name = "SECONDS", default_value_t = DEFAULT_READY_TIMEOUT_SECONDS)]
        timeout: u64,
    },
    /// Static health report of the project's `Assets/`: missing scripts, broken GUIDs, import settings, unused assets. Prints JSON.
    Health {
        #[command(flatten)]
        project: ProjectDir,
    },
    /// GUID dependencies of one asset: what it references and what references it. Prints JSON.
    Deps {
        #[command(flatten)]
        project: ProjectDir,
        /// Asset path relative to the project, for example `Assets/Art/hero.png`.
        #[arg(long, value_name = "ASSET")]
        path: String,
    },
    /// Sprites and textures with their import settings and normal map link. Prints JSON.
    Sprites {
        #[command(flatten)]
        project: ProjectDir,
    },
    /// Audio clips with their import settings, references and warnings. Prints JSON.
    Audio {
        #[command(flatten)]
        project: ProjectDir,
    },
    /// Prefabs with counts, variant and missing script flags. Prints JSON.
    Prefabs {
        #[command(flatten)]
        project: ProjectDir,
    },
    /// One prefab: hierarchy, components, overrides and 2D gizmos. Prints JSON.
    Prefab {
        #[command(flatten)]
        project: ProjectDir,
        /// Prefab path under the project, for example Assets/Prefab/Player.prefab.
        #[arg(long, value_name = "ASSET")]
        path: String,
    },
    /// Edit prefab fields as a surgical text patch. Prints JSON with the diff.
    #[command(mut_arg("property", |arg| arg.help("Field, for example m_Name or m_LocalPosition.x")))]
    PrefabPatch {
        #[command(flatten)]
        project: ProjectDir,
        /// Prefab path under the project.
        #[arg(long, value_name = "ASSET")]
        path: String,
        #[command(flatten)]
        patch: PatchArgs,
    },
    /// Animation clips with frame, event and collider curve counts. Prints JSON.
    Anims {
        #[command(flatten)]
        project: ProjectDir,
    },
    /// One animation clip: frames resolved to sprite rects, events, collider curves. Prints JSON.
    Anim {
        #[command(flatten)]
        project: ProjectDir,
        /// Clip path under the project, for example Assets/Animations/Run.anim.
        #[arg(long, value_name = "ASSET")]
        path: String,
    },
    /// Animator controllers with state, parameter, orphan and missing motion counts. Prints JSON.
    Animators {
        #[command(flatten)]
        project: ProjectDir,
    },
    /// One animator controller: parameters, layers, states, transitions, issues. Prints JSON.
    Animator {
        #[command(flatten)]
        project: ProjectDir,
        /// Controller path under the project, for example Assets/Animations/Player.controller.
        #[arg(long, value_name = "ASSET")]
        path: String,
    },
    /// ScriptableObject types (`.asset` MonoBehaviours grouped by script) with counts and anomalies. Prints JSON.
    Scriptables {
        #[command(flatten)]
        project: ProjectDir,
    },
    /// The data table of one ScriptableObject type: columns, rows, anomalies. Prints JSON.
    ScriptableTable {
        #[command(flatten)]
        project: ProjectDir,
        /// Script GUID or script name (case-insensitive).
        #[arg(long, value_name = "GUID_OR_NAME")]
        script: String,
    },
    /// Edit `.asset` fields as a surgical text patch. Prints JSON with the diff.
    #[command(
        mut_arg("file_id", |arg| arg.help("fileID of the MonoBehaviour block (with --property and --value)")),
        mut_arg("property", |arg| arg.help("Field name, for example reward"))
    )]
    ScriptablePatch {
        #[command(flatten)]
        project: ProjectDir,
        /// Asset path under the project, for example Assets/Data/Quest.asset.
        #[arg(long, value_name = "ASSET")]
        path: String,
        #[command(flatten)]
        patch: PatchArgs,
    },
    /// Sorting layers, `.unity` scenes (renderers, Light2D, missing scripts) and `.ldtk` maps. Prints JSON.
    Scenes {
        #[command(flatten)]
        project: ProjectDir,
    },
    /// Palette and pixel-art guard: partial alpha pixels, off-palette pixels, dominant colors. Prints JSON.
    Palette {
        #[command(flatten)]
        project: ProjectDir,
        /// Canonical colors, `#rrggbb` separated by commas.
        #[arg(long, value_name = "COLORS", allow_hyphen_values = true)]
        palette: Option<String>,
        /// Palette file (.gpl, .hex, .pal) relative to the project.
        #[arg(long = "palette-file", value_name = "REL")]
        palette_file: Option<String>,
        /// RGB distance (0-255) under which a color still counts as on-palette.
        #[arg(long, value_name = "N", default_value_t = 0)]
        tolerance: u8,
    },
    /// Asset footprint of `Assets/`, build scenes, Unity version and `LastBuild.buildreport` status. Prints JSON.
    Build {
        #[command(flatten)]
        project: ProjectDir,
    },
    /// Sync the Editor checkout on a ref: discard the Editor noise, check out and pull, refresh the open editor. Prints the JSON report; exit 1 when not passed.
    Sync {
        #[command(flatten)]
        project: ProjectDir,
        /// Branch, tag or commit to put the checkout on.
        #[arg(long = "ref", value_name = "REF")]
        target_ref: String,
        /// Base branch, where orphan `.meta` files are committed.
        #[arg(long, value_name = "BRANCH", default_value = DEFAULT_BASE_BRANCH)]
        base: String,
        /// Seconds to wait for the editor compile refresh.
        #[arg(long = "refresh-timeout", value_name = "SECONDS", default_value_t = DEFAULT_REFRESH_TIMEOUT_SECONDS)]
        refresh_timeout: u64,
    },
    /// Give the Editor checkout back to the base branch, same cleanup as `sync`. Prints the JSON report; exit 1 when not passed.
    Restore {
        #[command(flatten)]
        project: ProjectDir,
        /// Base branch to return to.
        #[arg(long, value_name = "BRANCH", default_value = DEFAULT_BASE_BRANCH)]
        base: String,
        /// Seconds to wait for the editor compile refresh.
        #[arg(long = "refresh-timeout", value_name = "SECONDS", default_value_t = DEFAULT_REFRESH_TIMEOUT_SECONDS)]
        refresh_timeout: u64,
    },
    /// Manage copy-on-write Unity `Library/` caches.
    Cow {
        #[command(subcommand)]
        op: UnityCowOp,
    },
}

#[derive(Subcommand, Debug)]
pub enum UnityCowOp {
    /// Check copy-on-write readiness, editor lock state and golden cache metadata.
    Doctor {
        #[command(flatten)]
        project: ProjectDir,
        /// Override the cache root directory instead of `<git-common-dir>`.
        #[arg(long = "cache-root", value_name = "PATH")]
        cache_root: Option<PathBuf>,
    },
    /// Seed the shared golden `Library/` cache from a Unity project.
    Seed {
        #[command(flatten)]
        project: ProjectDir,
        /// Override the cache root directory instead of `<git-common-dir>`.
        #[arg(long = "cache-root", value_name = "PATH")]
        cache_root: Option<PathBuf>,
        /// Replace an existing golden cache.
        #[arg(long)]
        force: bool,
    },
    /// Hydrate a worktree `Library/` from the shared golden cache.
    Hydrate {
        /// Unity worktree root.
        #[arg(long, value_name = "PATH")]
        project: PathBuf,
        /// Override the cache root directory instead of `<git-common-dir>`.
        #[arg(long = "cache-root", value_name = "PATH")]
        cache_root: Option<PathBuf>,
        /// Replace an existing `Library/` directory.
        #[arg(long)]
        force: bool,
    },
}
