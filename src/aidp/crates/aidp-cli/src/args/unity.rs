//! The `aidp unity` subcommand tree.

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
        /// Unity project root.
        #[arg(long, value_name = "PATH")]
        project: PathBuf,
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
        /// Unity project root.
        #[arg(long, value_name = "PATH")]
        project: PathBuf,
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
    /// Sync the Editor checkout on a ref: discard the Editor noise, check out and pull, refresh the open editor. Prints the JSON report; exit 1 when not passed.
    Sync {
        /// Unity project root.
        #[arg(long, value_name = "PATH")]
        project: PathBuf,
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
        /// Unity project root.
        #[arg(long, value_name = "PATH")]
        project: PathBuf,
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
        /// Unity project root.
        #[arg(long, value_name = "PATH")]
        project: PathBuf,
        /// Override the cache root directory instead of `<git-common-dir>`.
        #[arg(long = "cache-root", value_name = "PATH")]
        cache_root: Option<PathBuf>,
    },
    /// Seed the shared golden `Library/` cache from a Unity project.
    Seed {
        /// Unity project root.
        #[arg(long, value_name = "PATH")]
        project: PathBuf,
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
