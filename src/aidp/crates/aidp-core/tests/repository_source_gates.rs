//! Source-wide gates, run against one read of the repository's Rust sources: a walk and a read per
//! rule cost several seconds each under a virus scanner, so every rule shares one index.
//!
//! - boundary: no source reads a file outside the repository or from another repository
//! - panic net: no production source hides a panic or slices a timestamp by bytes
//! - raw calls: a call that has a shared piece stays in its listed sources, and each list only shrinks
//! - port traits: each port trait is declared once and implemented at least twice
//! - ureq: outbound HTTP never goes through a ureq free function
//! - provider isolation: the gateway reaches the Claude provider crate only from an allowlist
//! - crate boundaries: every crate depends only on the workspace crates listed for it
//! - test process: no test starts a program, real or fake; it mocks the port instead
//! - http routes: `http.rs` gains no route, a new one goes in the module of its domain
//! - inline tests: no production source holds a test module body, it lives in its own test file
//! - env names: an `AIDP_*` variable name is spelled in the registry only
//! - allow reasons: a production `allow` attribute states its reason

use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

const CRATES_DIR: &str = "crates";
const RUST_EXTENSION: &str = "rs";
const WORKSPACE_LEVELS_UP: &str = "../..";
const GIT_DIR: &str = ".git";
const TARGET_DIR_PREFIX: &str = "target";
const SOURCE_DIR: &str = "src";
const TESTS_DIR: &str = "tests";
const MANIFEST: &str = "Cargo.toml";
const READ_THREADS: usize = 16;
const LEADING_SEPARATOR: char = '/';

/// Split so this file never carries a literal `include` macro call of its own.
const INCLUDE_MACRO: &str = concat!("include", "_str!");

const RULE_BOUNDARY: &str = "boundary";
const RULE_ONE_PATH: &str = "one-path";
const PUB_USE_PATTERN: &str = r"(?m)^[ \t]*pub use ([^;]+);";
const REEXPORTED_CRATE_PREFIX: &str = "aidp_";
const RULE_PANIC_NET: &str = "panic-net";
const RULE_PORT_TRAITS: &str = "port-traits";
const RULE_UREQ: &str = "ureq-free-functions";
const RULE_PROVIDER_ISOLATION: &str = "provider-isolation";
const RULE_PROVIDER_LITERALS: &str = "provider-literals";
const RULE_CRATE_BOUNDARIES: &str = "crate-boundaries";
const RULE_HTTP_ROUTES: &str = "http-routes";
const RULE_TEST_PROCESS: &str = "test-process";
const RULE_INLINE_TESTS: &str = "inline-tests";
const RULE_ENV_NAMES: &str = "env-names";
const RULE_ALLOW_REASONS: &str = "allow-reasons";
/// An `allow` attribute, bare or inside `cfg_attr`, its quoted reason included.
const ALLOW_ATTRIBUTE_PATTERN: &str =
    r#"(?:#!?\[\s*|cfg_attr\([^\]]*?,\s*)allow\((?:[^")]|"[^"]*")*\)"#;
const ALLOW_REASON_PATTERN: &str = r#",\s*reason\s*=\s*""#;
/// A whole variable name between quotes; a prefix such as `AIDP_MCP_VALUE_` is not one.
const ENV_NAME_PATTERN: &str = r#""AIDP_[A-Z0-9_]*[A-Z0-9]""#;
/// The registry, the dependency-free daemon client and the test harness spell names themselves.
const ENV_NAME_OWNERS: &[&str] = &[
    "crates/aidp-util/src/env.rs",
    "crates/aidp-daemon-client/src/lib.rs",
    "crates/aidp-testkit/src/generated_ts.rs",
];
/// A `cfg(test)` attribute, any further attributes, then a module with a body.
const INLINE_TEST_MODULE_PATTERN: &str = r"(?m)^[ \t]*#\[cfg\((?:all\(|any\()?test\b[^\n]*\]\s*(?:#\[[^\n]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{";

/// A raw call that has a shared piece: its owners and remaining callers are listed, one per line.
struct RawCall {
    name: &'static str,
    pattern: &'static str,
    instead: &'static str,
    callers: &'static str,
}

const RAW_PROCESS_LAUNCH: RawCall = RawCall {
    name: "process-launch",
    pattern: r"\bCommand::(?:new|from)\b|\bCommand\s+as\s+\w",
    instead: "launch through bounded_process or tool_client",
    callers: include_str!("fixtures/raw_calls/process-launch.txt"),
};
const RAW_UREQ_AGENT: RawCall = RawCall {
    name: "ureq-agent",
    pattern: r"\bAgentBuilder::new\b|\bureq::(?:agent\b|builder\b|Agent::new\b)",
    instead: "use the crate's shared agent",
    callers: include_str!("fixtures/raw_calls/ureq-agent.txt"),
};
const RAW_FS_WRITE: RawCall = RawCall {
    name: "fs-write",
    pattern: r"\bfs::(?:write\b|rename\b|\{[^}]*\b(?:write|rename)\b)",
    instead: "write through aidp_util::fs::write_atomic",
    callers: include_str!("fixtures/raw_calls/fs-write.txt"),
};
const RAW_WALL_CLOCK: RawCall = RawCall {
    name: "wall-clock",
    pattern: r"\b(?:Utc|SystemTime)::now\b",
    instead: "read the time through aidp_core::clock",
    callers: include_str!("fixtures/raw_calls/wall-clock.txt"),
};
const RAW_THREAD_SLEEP: RawCall = RawCall {
    name: "thread-sleep",
    pattern: r"\bthread::(?:sleep\b|\{[^}]*\bsleep\b)",
    instead: "wait through Shutdown::sleep",
    callers: include_str!("fixtures/raw_calls/thread-sleep.txt"),
};
const RAW_THREAD_SPAWN: RawCall = RawCall {
    name: "thread-spawn",
    pattern: r"\bthread::(?:spawn\b|\{[^}]*\bspawn\b)",
    instead: "start it through the gateway threads module",
    callers: include_str!("fixtures/raw_calls/thread-spawn.txt"),
};
const RAW_MUTEX_LOCK: RawCall = RawCall {
    name: "mutex-lock",
    pattern: r"\.lock\(\)",
    instead: "lock through aidp_util::sync",
    callers: include_str!("fixtures/raw_calls/mutex-lock.txt"),
};
const RAW_RFC3339: RawCall = RawCall {
    name: "rfc3339",
    pattern: r"\bto_rfc3339",
    instead: "format through aidp_util::time",
    callers: include_str!("fixtures/raw_calls/rfc3339.txt"),
};
const RAW_ENV_READ: RawCall = RawCall {
    name: "env-read",
    pattern: r"\benv::(?:var(?:_os)?\b|\{[^}]*\bvar(?:_os)?\b)",
    instead: "read it through aidp_util::env",
    callers: include_str!("fixtures/raw_calls/env-read.txt"),
};
const RAW_CALLS: &[&RawCall] = &[
    &RAW_PROCESS_LAUNCH,
    &RAW_UREQ_AGENT,
    &RAW_FS_WRITE,
    &RAW_WALL_CLOCK,
    &RAW_THREAD_SLEEP,
    &RAW_THREAD_SPAWN,
    &RAW_MUTEX_LOCK,
    &RAW_RFC3339,
    &RAW_ENV_READ,
];

/// What a test would start a program with: the process API, the runners of the real system and the
/// built executables.
const TEST_PROCESS_FRAGMENTS: &[&str] = &[
    "Command::new(",
    "OsProcessRunner",
    "GitCli",
    "CARGO_BIN_EXE_",
    "cargo_bin",
];
/// Tests that name a fragment and start nothing: this file, the refusal of the system runner when
/// offline, the command a provider hands over, and a `clap` parser.
const TEST_PROCESS_ALLOWLIST: &[&str] = &[
    "crates/aidp-core/tests/repository_source_gates.rs",
    "crates/aidp-core/tests/unit/offline_tests.rs",
    "crates/aidp-gateway/tests/unit/remote_sessions_tests.rs",
    "crates/aidp-cli/tests/unit/choices_tests.rs",
];

const HTTP_ROUTER: &str = "crates/aidp-gateway/src/http.rs";
const HTTP_ROUTE_PATTERN: &str = r"Method::(?:Get|Post|Put|Delete|Patch),";
/// Routes matched in [`HTTP_ROUTER`] itself: none, each one lives in the module of its domain.
const HTTP_ROUTER_ROUTES: usize = 0;

const WORKSPACE_CRATE_PREFIX: &str = "aidp-";
/// What a provider and the base they share may depend on: never a gateway layer nor another provider.
const PROVIDER_DEPENDENCIES: &[&str] = &[
    "aidp-agents",
    "aidp-api-types",
    "aidp-core",
    "aidp-provider-stdio",
    "aidp-testkit",
    "aidp-util",
    "aidp-workspace-hack",
];
/// Each crate with the only workspace crates its manifest may name.
const CRATE_BOUNDARIES: &[(&str, &[&str])] = &[
    ("aidp-util", &[]),
    ("aidp-daemon-client", &[]),
    ("aidp-agents", &["aidp-api-types", "aidp-util"]),
    ("aidp-flows", &["aidp-api-types", "aidp-fsm", "aidp-util"]),
    ("aidp-provider-antigravity", PROVIDER_DEPENDENCIES),
    ("aidp-provider-claude", PROVIDER_DEPENDENCIES),
    ("aidp-provider-gemini", PROVIDER_DEPENDENCIES),
    ("aidp-provider-hermes", PROVIDER_DEPENDENCIES),
    ("aidp-provider-stdio", PROVIDER_DEPENDENCIES),
    ("aidp-api-types", &["aidp-api-types", "aidp-testkit"]),
    (
        "aidp-cli",
        &[
            "aidp-agents",
            "aidp-api-types",
            "aidp-core",
            "aidp-daemon-client",
            "aidp-flows",
            "aidp-gateway",
            "aidp-gateway-base",
            "aidp-gateway-flows",
            "aidp-gateway-runs",
            "aidp-gateway-sessions",
            "aidp-integrations",
            "aidp-memory",
            "aidp-state",
            "aidp-testkit",
            "aidp-tickets",
            "aidp-unity",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-core",
        &[
            "aidp-agents",
            "aidp-state",
            "aidp-testkit",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    ("aidp-fsm", &["aidp-workspace-hack"]),
    (
        "aidp-gateway",
        &[
            "aidp-agents",
            "aidp-api-types",
            "aidp-core",
            "aidp-daemon-client",
            "aidp-flows",
            "aidp-gateway",
            "aidp-gateway-base",
            "aidp-gateway-flows",
            "aidp-gateway-runs",
            "aidp-gateway-sessions",
            "aidp-integrations",
            "aidp-memory",
            "aidp-provider-claude",
            "aidp-state",
            "aidp-testkit",
            "aidp-tickets",
            "aidp-unity",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-gateway-base",
        &[
            "aidp-agents",
            "aidp-core",
            "aidp-daemon-client",
            "aidp-flows",
            "aidp-integrations",
            "aidp-state",
            "aidp-testkit",
            "aidp-tickets",
            "aidp-unity",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-gateway-flows",
        &[
            "aidp-agents",
            "aidp-api-types",
            "aidp-core",
            "aidp-daemon-client",
            "aidp-flows",
            "aidp-fsm",
            "aidp-gateway-base",
            "aidp-gateway-runs",
            "aidp-gateway-sessions",
            "aidp-integrations",
            "aidp-state",
            "aidp-testkit",
            "aidp-tickets",
            "aidp-unity",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-gateway-runs",
        &[
            "aidp-agents",
            "aidp-core",
            "aidp-fsm",
            "aidp-gateway-base",
            "aidp-gateway-sessions",
            "aidp-memory",
            "aidp-state",
            "aidp-testkit",
            "aidp-tickets",
            "aidp-unity",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-gateway-sessions",
        &[
            "aidp-agents",
            "aidp-api-types",
            "aidp-core",
            "aidp-daemon-client",
            "aidp-fsm",
            "aidp-gateway-base",
            "aidp-integrations",
            "aidp-provider-antigravity",
            "aidp-provider-claude",
            "aidp-provider-gemini",
            "aidp-provider-hermes",
            "aidp-state",
            "aidp-testkit",
            "aidp-tickets",
            "aidp-unity",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-integrations",
        &[
            "aidp-core",
            "aidp-flows",
            "aidp-testkit",
            "aidp-tickets",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-memory",
        &[
            "aidp-core",
            "aidp-daemon-client",
            "aidp-state",
            "aidp-testkit",
            "aidp-tickets",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-state",
        &["aidp-state", "aidp-util", "aidp-workspace-hack"],
    ),
    (
        "aidp-testkit",
        &[
            "aidp-agents",
            "aidp-core",
            "aidp-memory",
            "aidp-state",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-tickets",
        &[
            "aidp-core",
            "aidp-fsm",
            "aidp-state",
            "aidp-testkit",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    (
        "aidp-unity",
        &[
            "aidp-api-types",
            "aidp-core",
            "aidp-testkit",
            "aidp-unity",
            "aidp-util",
            "aidp-workspace-hack",
        ],
    ),
    ("aidp-workspace-hack", &[]),
];
/// Sources that read the Studio checkout on purpose: the generated TypeScript bindings test.
const BOUNDARY_ALLOWLIST: &[&str] = &["crates/aidp-api-types/tests/unit/ts_bindings_tests.rs"];

const PROVIDER_FENCED_DIRS: &[&str] = &[
    "crates/aidp-gateway/src",
    "crates/aidp-gateway-base/src",
    "crates/aidp-gateway-sessions/src",
    "crates/aidp-gateway-runs/src",
    "crates/aidp-gateway-flows/src",
    "crates/aidp-cli/src",
];
const PROVIDER_CRATES: &[&str] = &[
    "aidp_provider_claude",
    "aidp_provider_gemini",
    "aidp_provider_antigravity",
    "aidp_provider_hermes",
    "aidp_provider_stdio",
];
const NEUTRAL_SRC_DIRS: &[&str] = &[
    "crates/aidp-api-types/src",
    "crates/aidp-daemon-client/src",
    "crates/aidp-gateway/src",
    "crates/aidp-gateway-base/src",
    "crates/aidp-gateway-sessions/src",
    "crates/aidp-gateway-runs/src",
    "crates/aidp-gateway-flows/src",
    "crates/aidp-testkit/src",
    "crates/aidp-unity/src",
    "crates/aidp-core/src",
    "crates/aidp-tickets/src",
    "crates/aidp-memory/src",
    "crates/aidp-integrations/src",
    "crates/aidp-state/src",
    "crates/aidp-fsm/src",
    "crates/aidp-util/src",
    "crates/aidp-agents/src",
    "crates/aidp-cli/src",
    "crates/aidp-flows/src",
];
const PROVIDER_LITERALS: &[&str] = &[".claude", "ANTHROPIC_", "\"claude\""];
const PROVIDER_LITERAL_ALLOWLIST: &[&str] = &[
    "crates/aidp-api-types/src/models/constants/host_auth.rs",
    "crates/aidp-gateway-base/src/models/constants/provider_settings.rs",
    "crates/aidp-gateway-base/src/models/session_record.rs",
    "crates/aidp-gateway-sessions/src/models/constants/quota_eval.rs",
    "crates/aidp-gateway-sessions/src/session_agent_events.rs",
    "crates/aidp-gateway/src/models/constants/slash_commands.rs",
    "crates/aidp-gateway/src/owned_sessions.rs",
    "crates/aidp-gateway/src/provider_quotas.rs",
    "crates/aidp-gateway/src/slash_commands.rs",
    "crates/aidp-gateway/src/terminals.rs",
    "crates/aidp-gateway/src/tests/units/remote_sessions_tests.rs",
    "crates/aidp-tickets/src/models/constants/default_config.rs",
    "crates/aidp-agents/src/config.rs",
    "crates/aidp-core/src/models/constants/skills.rs",
    "crates/aidp-core/src/toolset.rs",
    "crates/aidp-tickets/src/config.rs",
    "crates/aidp-tickets/src/models/constants/default_config.rs",
    "crates/aidp-memory/src/context.rs",
    "crates/aidp-memory/src/models/constants/paths.rs",
    "crates/aidp-cli/src/args/gh.rs",
    "crates/aidp-cli/src/args/setup.rs",
    "crates/aidp-flows/src/models/constants/ai_reviewer.rs",
];
/// The only source allowed to name a provider crate: the registry that launches them.
const PROVIDER_CRATE_ALLOWLIST: &[&str] =
    &["crates/aidp-gateway-sessions/src/builtin_providers.rs"];

/// Top-level entries of the skill and of the e2e suite: they are never read from here.
const FOREIGN_ENTRIES: &[&str] = &[
    "templates",
    "agents",
    "commands",
    "hooks",
    "SKILL.md",
    "USER-GUIDE.md",
    "benchmark",
];
/// `include_str!`, `include_bytes!` and `#[path]`: relative to the file that holds them.
const FILE_RELATIVE_PATTERN: &str =
    r#"(?:include_str!|include_bytes!)\(\s*"([^"]+)"|#\[path\s*=\s*"([^"]+)"\]"#;
/// `concat!(env!("CARGO_MANIFEST_DIR"), "...")` and `...(env!("CARGO_MANIFEST_DIR")).join("...")`:
/// relative to the crate.
const CRATE_RELATIVE_PATTERN: &str = r#"concat!\(\s*env!\("CARGO_MANIFEST_DIR"\)\s*,\s*"([^"]+)"|env!\("CARGO_MANIFEST_DIR"\)\)\s*\.join\(\s*"([^"]+)""#;

/// Source fragments no production crate may contain, each split with `concat!`
/// so this file never carries the literal it forbids.
const FORBIDDEN_PANIC_NET_FRAGMENTS: &[&str] = &[
    concat!("catch", "_unwind"),
    concat!("expect(\"model-prices.json", " must be valid\")"),
    concat!("started_at", "[..10]"),
];
/// Crate whose panic-behaviour tests legitimately need the forbidden fragments.
const TEST_HARNESS_CRATE_DIR: &str = "aidp-testkit";
/// The single production file allowed to catch a panic: the gateway's resident-loop
/// supervisor, which counts and logs every panic instead of hiding it.
const RESIDENT_LOOP_SUPERVISOR: &str = "aidp-gateway-base/src/threads.rs";

/// Attribute of an item that only test builds compile.
const TEST_MODULE_MARKER: &str = "#[cfg(test)]";
/// The port traits, each with the file name that declares it.
const PORT_TRAITS: &[(&str, &str)] = &[
    ("Clock", "clock.rs"),
    ("IdGen", "id.rs"),
    ("Git", "git.rs"),
    ("ProcessRunner", "process_runner.rs"),
];
const MINIMUM_IMPL_COUNT: usize = 2;

/// Call prefixes that build a request on ureq's implicit, timeout-less agent.
const FORBIDDEN_UREQ_CALLS: [&str; 5] = [
    "ureq::get(",
    "ureq::post(",
    "ureq::put(",
    "ureq::delete(",
    "ureq::request(",
];

/// A Rust source of the repository: its path from the repository root and its text.
struct SourceFile {
    relative: PathBuf,
    content: String,
}

fn workspace_root() -> PathBuf {
    normalize(&Path::new(env!("CARGO_MANIFEST_DIR")).join(WORKSPACE_LEVELS_UP))
}

/// `path` with every `.` and `..` resolved lexically, without touching the disk.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Every `.rs` file under `root` with its text, skipping `target*` and `.git`, each read once
/// across `READ_THREADS` threads: a virus scanner makes each open slow, not the disk.
fn load_sources(root: &Path) -> Vec<SourceFile> {
    let paths: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            !(entry.file_type().is_dir()
                && (name == GIT_DIR || name.starts_with(TARGET_DIR_PREFIX)))
        })
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.path().extension().and_then(|ext| ext.to_str()) == Some(RUST_EXTENSION)
        })
        .map(|entry| entry.into_path())
        .collect();
    let chunk_size = paths.len().div_ceil(READ_THREADS).max(1);
    std::thread::scope(|scope| {
        let handles: Vec<_> = paths
            .chunks(chunk_size)
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|path| SourceFile {
                            relative: path.strip_prefix(root).unwrap_or(path).to_path_buf(),
                            content: fs::read_to_string(path).unwrap_or_default(),
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("reader thread"))
            .collect()
    })
}

fn under(source: &SourceFile, dir: &str) -> bool {
    source.relative.starts_with(dir)
}

fn file_name(source: &SourceFile) -> &str {
    source
        .relative
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
}

fn violation_line(rule: &str, detail: String) -> String {
    format!("[{rule}] {detail}")
}

/// Why `target`, read from `file`, breaks the boundary; `None` when it stays inside.
fn boundary_violation(root: &Path, file: &Path, target: &Path) -> Option<String> {
    let Ok(relative) = target.strip_prefix(root) else {
        return Some(format!(
            "{} reads {} outside the repository",
            file.display(),
            target.display()
        ));
    };
    let first = relative
        .components()
        .next()?
        .as_os_str()
        .to_string_lossy()
        .to_string();
    FOREIGN_ENTRIES.contains(&first.as_str()).then(|| {
        format!(
            "{} reads {}, which belongs to another repository; use fixtures/ instead",
            file.display(),
            relative.display()
        )
    })
}

fn captured(regex: &Regex, text: &str) -> Vec<String> {
    regex
        .captures_iter(text)
        .filter_map(|caps| {
            caps.iter()
                .skip(1)
                .flatten()
                .next()
                .map(|m| m.as_str().to_string())
        })
        .collect()
}

fn boundary_rule(root: &Path, sources: &[SourceFile]) -> Vec<String> {
    let file_relative = Regex::new(FILE_RELATIVE_PATTERN).unwrap();
    let crate_relative = Regex::new(CRATE_RELATIVE_PATTERN).unwrap();
    let mut violations = Vec::new();
    for source in sources.iter().filter(|source| {
        under(source, CRATES_DIR)
            && !BOUNDARY_ALLOWLIST
                .iter()
                .any(|allowed| source.relative == Path::new(allowed))
    }) {
        let file = root.join(&source.relative);
        let file_dir = file.parent().expect("file directory").to_path_buf();
        let crate_name = source
            .relative
            .components()
            .nth(1)
            .expect("crate directory");
        let crate_dir = root.join(CRATES_DIR).join(crate_name.as_os_str());
        for path in captured(&file_relative, &source.content) {
            violations.extend(boundary_violation(
                root,
                &file,
                &normalize(&file_dir.join(&path)),
            ));
        }
        for path in captured(&crate_relative, &source.content) {
            let relative = path.trim_start_matches(LEADING_SEPARATOR);
            violations.extend(boundary_violation(
                root,
                &file,
                &normalize(&crate_dir.join(relative)),
            ));
        }
    }
    violations
        .into_iter()
        .map(|detail| violation_line(RULE_BOUNDARY, detail))
        .collect()
}

/// True for a crate's `tests` folder and the resident-loop supervisor.
fn is_exempt_from_panic_gate(crates_dir: &Path, source: &Path) -> bool {
    let relative = source.strip_prefix(crates_dir).unwrap_or(source);
    let mut components = relative
        .components()
        .skip(1)
        .map(|component| component.as_os_str());
    let in_tests = components.next().is_some_and(|name| name == TESTS_DIR);
    in_tests || relative == Path::new(RESIDENT_LOOP_SUPERVISOR)
}

fn panic_net_rule(sources: &[SourceFile]) -> Vec<String> {
    let crates_dir = Path::new(CRATES_DIR);
    sources
        .iter()
        .filter(|source| under(source, CRATES_DIR))
        .filter(|source| {
            source
                .relative
                .components()
                .nth(1)
                .is_none_or(|name| name.as_os_str() != TEST_HARNESS_CRATE_DIR)
        })
        .filter(|source| !is_exempt_from_panic_gate(crates_dir, &source.relative))
        .flat_map(|source| {
            FORBIDDEN_PANIC_NET_FRAGMENTS
                .iter()
                .filter(|fragment| source.content.contains(**fragment))
                .map(|fragment| {
                    violation_line(
                        RULE_PANIC_NET,
                        format!("{}: contains `{fragment}`", source.relative.display()),
                    )
                })
        })
        .collect()
}

/// Where a line stands relative to a test-only item, with the indentation of that item.
#[derive(Clone, Copy)]
enum TestItem {
    Outside,
    Attribute(usize),
    Block(usize),
    Statement(usize),
}

/// `content` as (production, test-only items), each blanking the other's lines to keep numbers.
fn split_test_items(content: &str) -> (String, String) {
    let mut production = String::new();
    let mut tests = String::new();
    let mut item = TestItem::Outside;
    for line in content.lines() {
        let code = line.trim_start();
        let indent = line.len() - code.len();
        if let TestItem::Statement(depth) = item {
            let continues = code.is_empty()
                || indent > depth
                || (indent == depth
                    && (code.starts_with([')', ']', '}', '{']) || code.starts_with("where")));
            if !continues {
                item = TestItem::Outside;
            }
        }
        let in_test = match item {
            TestItem::Outside if code.starts_with(TEST_MODULE_MARKER) => {
                item = TestItem::Attribute(indent);
                true
            }
            TestItem::Outside => false,
            TestItem::Attribute(depth) => {
                if indent == depth && !code.is_empty() && !code.starts_with(['#', '/', ')', ']']) {
                    item = if line.trim_end().ends_with('{') {
                        TestItem::Block(depth)
                    } else {
                        TestItem::Statement(depth)
                    };
                }
                true
            }
            TestItem::Block(depth) => {
                if indent == depth && code.starts_with('}') {
                    item = TestItem::Outside;
                }
                true
            }
            TestItem::Statement(_) => true,
        };
        let (kept, blanked) = if in_test {
            (&mut tests, &mut production)
        } else {
            (&mut production, &mut tests)
        };
        kept.push_str(line);
        kept.push('\n');
        blanked.push('\n');
    }
    (production, tests)
}

/// `content` without its test-only items, each left as blank lines.
fn production_slice(content: &str) -> String {
    split_test_items(content).0
}

/// True if `content` declares `pub trait <trait_name>` or `trait <trait_name>`.
fn declares_trait(content: &str, trait_name: &str) -> bool {
    let owned = format!("trait {trait_name}");
    content.lines().any(|line| {
        line.trim_start()
            .trim_start_matches("pub ")
            .starts_with(&owned)
    })
}

fn port_traits_rule(sources: &[SourceFile]) -> Vec<String> {
    let crate_sources: Vec<&SourceFile> = sources
        .iter()
        .filter(|source| under(source, CRATES_DIR))
        .collect();
    let mut failures = Vec::new();
    for (trait_name, owner_file_name) in PORT_TRAITS {
        let declared = crate_sources.iter().any(|source| {
            file_name(source) == *owner_file_name && declares_trait(&source.content, trait_name)
        });
        if !declared {
            failures.push(format!(
                "trait {trait_name} not declared in a file named {owner_file_name} under {CRATES_DIR}"
            ));
            continue;
        }
        let needle = format!("impl {trait_name} for");
        let impl_count: usize = crate_sources
            .iter()
            .map(|source| source.content.matches(needle.as_str()).count())
            .sum();
        if impl_count < MINIMUM_IMPL_COUNT {
            failures.push(format!(
                "trait {trait_name} has only {impl_count} `impl {trait_name} for` occurrence(s), expected at least {MINIMUM_IMPL_COUNT}"
            ));
        }
    }
    failures
        .into_iter()
        .map(|detail| violation_line(RULE_PORT_TRAITS, detail))
        .collect()
}

/// True for `crates/<crate>/src/...`.
fn is_production_source(source: &SourceFile) -> bool {
    let mut components = source.relative.components().map(|part| part.as_os_str());
    components.next().is_some_and(|name| name == CRATES_DIR)
        && components.nth(1).is_some_and(|name| name == SOURCE_DIR)
}

/// Outbound HTTP must go through a shared ureq agent with explicit timeouts, never a free function.
fn ureq_rule(sources: &[SourceFile]) -> Vec<String> {
    sources
        .iter()
        .filter(|source| is_production_source(source))
        .flat_map(|source| {
            source
                .content
                .lines()
                .enumerate()
                .filter(|(_, line)| FORBIDDEN_UREQ_CALLS.iter().any(|call| line.contains(call)))
                .map(move |(index, _)| {
                    violation_line(
                        RULE_UREQ,
                        format!("{}:{}", source.relative.display(), index + 1),
                    )
                })
        })
        .collect()
}

/// No gateway or cli source outside [`PROVIDER_CRATE_ALLOWLIST`] may name a provider crate.
fn provider_isolation_rule(sources: &[SourceFile]) -> Vec<String> {
    sources
        .iter()
        .filter(|source| PROVIDER_FENCED_DIRS.iter().any(|dir| under(source, dir)))
        .filter(|source| {
            PROVIDER_CRATES
                .iter()
                .any(|name| source.content.contains(name))
        })
        .filter(|source| {
            !PROVIDER_CRATE_ALLOWLIST
                .iter()
                .any(|allowed| source.relative == Path::new(allowed))
        })
        .map(|source| {
            violation_line(
                RULE_PROVIDER_ISOLATION,
                source.relative.display().to_string(),
            )
        })
        .collect()
}

/// Neutral crates name no provider path or program outside [`PROVIDER_LITERAL_ALLOWLIST`].
fn provider_literals_rule(sources: &[SourceFile]) -> Vec<String> {
    sources
        .iter()
        .filter(|source| NEUTRAL_SRC_DIRS.iter().any(|dir| under(source, dir)))
        .filter(|source| {
            PROVIDER_LITERALS
                .iter()
                .any(|lit| source.content.contains(lit))
        })
        .filter(|source| {
            !PROVIDER_LITERAL_ALLOWLIST
                .iter()
                .any(|allowed| source.relative == Path::new(allowed))
        })
        .map(|source| {
            violation_line(
                RULE_PROVIDER_LITERALS,
                source.relative.display().to_string(),
            )
        })
        .collect()
}

/// No manifest line of `krate` may depend on an `aidp-*` crate outside `allowed`.
fn crate_boundary_rule(krate: &str, manifest: &str, allowed: &[&str]) -> Vec<String> {
    manifest
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with(WORKSPACE_CRATE_PREFIX) && line.contains('='))
        .filter(|line| {
            let name = line.split(['.', ' ', '=']).next().unwrap_or_default();
            !allowed.contains(&name)
        })
        .map(|line| violation_line(RULE_CRATE_BOUNDARIES, format!("{krate}: {line}")))
        .collect()
}

/// A crate holding a source must have its entry in `table`.
fn unlisted_crates_rule(sources: &[SourceFile], table: &[(&str, &[&str])]) -> Vec<String> {
    let unlisted: std::collections::BTreeSet<String> = sources
        .iter()
        .filter(|source| under(source, CRATES_DIR))
        .filter_map(|source| source.relative.components().nth(1))
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .filter(|krate| !table.iter().any(|(listed, _)| listed == krate))
        .collect();
    unlisted
        .into_iter()
        .map(|krate| {
            violation_line(
                RULE_CRATE_BOUNDARIES,
                format!("{krate}: list its allowed dependencies in CRATE_BOUNDARIES"),
            )
        })
        .collect()
}

/// [`HTTP_ROUTER`] matches exactly `expected` routes, so it can only shrink.
fn http_routes_rule(sources: &[SourceFile], expected: usize) -> Vec<String> {
    let route = Regex::new(HTTP_ROUTE_PATTERN).unwrap();
    sources
        .iter()
        .filter(|source| source.relative == Path::new(HTTP_ROUTER))
        .filter_map(|source| {
            let found = route.find_iter(&production_slice(&source.content)).count();
            let advice = match found.cmp(&expected) {
                std::cmp::Ordering::Equal => return None,
                std::cmp::Ordering::Greater => "add the route to the module of its domain",
                std::cmp::Ordering::Less => "lower HTTP_ROUTER_ROUTES",
            };
            Some(violation_line(
                RULE_HTTP_ROUTES,
                format!("{HTTP_ROUTER}: {found} routes, {expected} expected: {advice}"),
            ))
        })
        .collect()
}

/// `call` is made by the production sources of `allowed` only, and each of them still makes it.
fn raw_call_rule(sources: &[SourceFile], call: &RawCall, allowed: &[&str]) -> Vec<String> {
    let pattern = Regex::new(call.pattern).expect("raw call pattern");
    let callers: Vec<String> = sources
        .iter()
        .filter(|source| is_production_source(source) && !under(source, "crates/aidp-testkit"))
        .filter(|source| {
            without_comments(&production_slice(&source.content))
                .lines()
                .any(|line| pattern.is_match(line))
        })
        .map(|source| source.relative.to_string_lossy().replace('\\', "/"))
        .collect();
    let added = callers
        .iter()
        .filter(|path| !allowed.contains(&path.as_str()))
        .map(|path| format!("{path}: {}", call.instead));
    let gone = allowed
        .iter()
        .filter(|path| !callers.iter().any(|caller| caller == *path))
        .map(|path| {
            format!(
                "{path}: remove it from fixtures/raw_calls/{}.txt",
                call.name
            )
        });
    added
        .chain(gone)
        .map(|detail| violation_line(call.name, detail))
        .collect()
}

/// The test-only items of `content`, at their own line numbers.
fn test_slice(content: &str) -> String {
    split_test_items(content).1
}

/// No test, nor the test toolkit, starts a program: neither a real one nor a fake one.
fn test_process_rule(sources: &[SourceFile]) -> Vec<String> {
    sources
        .iter()
        .filter(|source| under(source, CRATES_DIR))
        .filter(|source| {
            !TEST_PROCESS_ALLOWLIST
                .iter()
                .any(|allowed| source.relative == Path::new(allowed))
        })
        .flat_map(|source| {
            let in_toolkit = under(source, "crates/aidp-testkit");
            let tested = if is_production_source(source) && !in_toolkit {
                test_slice(&source.content)
            } else {
                source.content.clone()
            };
            let found: Vec<String> = tested
                .lines()
                .enumerate()
                .filter(|(_, line)| !line.trim_start().starts_with("//"))
                .filter(|(_, line)| {
                    TEST_PROCESS_FRAGMENTS
                        .iter()
                        .any(|fragment| line.contains(fragment))
                })
                .map(move |(index, _)| {
                    violation_line(
                        RULE_TEST_PROCESS,
                        format!(
                            "{}:{}: mock the port instead of starting a program",
                            source.relative.display(),
                            index + 1
                        ),
                    )
                })
                .collect();
            found
        })
        .collect()
}

/// Unit tests live in `tests/unit/`, attached with `#[path]`: never in the source they test.
fn inline_tests_rule(sources: &[SourceFile]) -> Vec<String> {
    let module = Regex::new(INLINE_TEST_MODULE_PATTERN).unwrap();
    sources
        .iter()
        .filter(|source| is_production_source(source))
        .flat_map(|source| {
            module.find_iter(&source.content).map(|found| {
                let line = source.content[..found.start()].matches('\n').count() + 1;
                violation_line(
                    RULE_INLINE_TESTS,
                    format!(
                        "{}:{line}: move the test module to tests/unit/",
                        source.relative.display()
                    ),
                )
            })
        })
        .collect()
}

fn env_names_rule(sources: &[SourceFile]) -> Vec<String> {
    let name = Regex::new(ENV_NAME_PATTERN).expect("env name pattern");
    sources
        .iter()
        .filter(|source| is_production_source(source))
        .filter(|source| {
            !ENV_NAME_OWNERS
                .iter()
                .any(|owner| source.relative == Path::new(owner))
        })
        .flat_map(|source| {
            captured_lines(&name, &production_slice(&source.content))
                .into_iter()
                .map(|(line, found)| {
                    violation_line(
                        RULE_ENV_NAMES,
                        format!("{}:{line}: spells {found}", source.relative.display()),
                    )
                })
        })
        .collect()
}

/// `content` with its comment lines left blank, line numbers kept.
fn without_comments(content: &str) -> String {
    content
        .lines()
        .map(|line| match line.trim_start().starts_with("//") {
            true => "",
            false => line,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn allow_reasons_rule(sources: &[SourceFile]) -> Vec<String> {
    let attribute = Regex::new(ALLOW_ATTRIBUTE_PATTERN).expect("allow pattern");
    let reason = Regex::new(ALLOW_REASON_PATTERN).expect("reason pattern");
    sources
        .iter()
        .filter(|source| is_production_source(source))
        .flat_map(|source| {
            let code = without_comments(&production_slice(&source.content));
            attribute
                .find_iter(&code)
                .filter(|found| !reason.is_match(found.as_str()))
                .map(|found| {
                    let line = code[..found.start()].matches('\n').count() + 1;
                    violation_line(
                        RULE_ALLOW_REASONS,
                        format!(
                            "{}:{line}: add `reason = \"...\"` to the allow",
                            source.relative.display()
                        ),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Every match of `regex` in `content`, with its line number.
fn captured_lines(regex: &Regex, content: &str) -> Vec<(usize, String)> {
    content
        .lines()
        .enumerate()
        .flat_map(|(index, line)| {
            regex
                .find_iter(line)
                .map(move |found| (index + 1, found.as_str().to_string()))
        })
        .collect()
}

/// The leaf paths of a `use` tree: `a::{b, c::D}` gives `a::b` and `a::c::D`.
fn use_leaves(tree: &str, prefix: &[String], leaves: &mut Vec<Vec<String>>) {
    let mut depth = 0;
    let mut start = 0;
    let mut parts = Vec::new();
    for (index, found) in tree.char_indices() {
        match found {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&tree[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&tree[start..]);
    for part in parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
    {
        let (head, group) = match part.split_once('{') {
            Some((head, group)) => (head, group.strip_suffix('}')),
            None => (part, None),
        };
        let mut path = prefix.to_vec();
        path.extend(
            head.split("::")
                .map(|segment| segment.split(" as ").next().unwrap_or(segment).trim())
                .filter(|segment| !segment.is_empty())
                .map(str::to_string),
        );
        match group {
            Some(group) => use_leaves(group, &path, leaves),
            None => leaves.push(path),
        }
    }
}

/// Whether every module on the way to the re-exported item is already public.
fn is_second_path(
    modules: &HashMap<String, &str>,
    krate: &str,
    file: &str,
    leaf: &[String],
) -> bool {
    let mut file = file.to_string();
    let mut segments = &leaf[..leaf.len() - 1];
    match segments.first().map(String::as_str) {
        Some("crate") => {
            file = format!("{krate}/src/lib.rs");
            segments = &segments[1..];
        }
        Some("self") => segments = &segments[1..],
        _ => {}
    }
    for segment in segments {
        let declaration = format!("pub mod {segment};");
        let public = modules
            .get(&file)
            .is_some_and(|content| content.lines().any(|line| line.trim_end() == declaration));
        if !public {
            return false;
        }
        let directory = file
            .strip_suffix("/lib.rs")
            .or_else(|| file.strip_suffix("/mod.rs"))
            .unwrap_or_else(|| file.trim_end_matches(".rs"));
        let flat = format!("{directory}/{segment}.rs");
        file = if modules.contains_key(&flat) {
            flat
        } else {
            format!("{directory}/{segment}/mod.rs")
        };
    }
    !segments.is_empty()
}

fn one_path_rule(sources: &[SourceFile]) -> Vec<String> {
    let modules: HashMap<String, &str> = sources
        .iter()
        .map(|source| {
            let relative = source.relative.to_string_lossy().replace('\\', "/");
            (relative, source.content.as_str())
        })
        .collect();
    let pub_use = Regex::new(PUB_USE_PATTERN).expect("pub use pattern");
    let mut violations = Vec::new();
    for (file, content) in &modules {
        let Some((krate, _)) = file.split_once("/src/") else {
            continue;
        };
        for found in pub_use.captures_iter(content) {
            let mut leaves = Vec::new();
            use_leaves(&found[1], &[], &mut leaves);
            for leaf in leaves {
                if leaf[0].starts_with(REEXPORTED_CRATE_PREFIX)
                    || is_second_path(&modules, krate, file, &leaf)
                {
                    violations.push(format!(
                        "[{RULE_ONE_PATH}] {file}: `pub use {}` gives a second path",
                        leaf.join("::")
                    ));
                }
            }
        }
    }
    violations.sort();
    violations
}

#[test]
fn repository_sources_respect_every_gate() {
    let root = workspace_root();
    let sources = load_sources(&root);
    assert!(
        sources.iter().any(|source| under(source, CRATES_DIR)),
        "no Rust source under {}",
        root.display()
    );
    let mut violations = boundary_rule(&root, &sources);
    violations.extend(panic_net_rule(&sources));
    violations.extend(port_traits_rule(&sources));
    violations.extend(ureq_rule(&sources));
    violations.extend(provider_isolation_rule(&sources));
    violations.extend(provider_literals_rule(&sources));
    violations.extend(unlisted_crates_rule(&sources, CRATE_BOUNDARIES));
    for (krate, allowed) in CRATE_BOUNDARIES {
        let manifest = fs::read_to_string(root.join(CRATES_DIR).join(krate).join(MANIFEST))
            .unwrap_or_else(|error| panic!("manifest of {krate}: {error}"));
        violations.extend(crate_boundary_rule(krate, &manifest, allowed));
    }
    violations.extend(http_routes_rule(&sources, HTTP_ROUTER_ROUTES));
    for call in RAW_CALLS {
        let allowed: Vec<&str> = call.callers.lines().collect();
        violations.extend(raw_call_rule(&sources, call, &allowed));
    }
    violations.extend(test_process_rule(&sources));
    violations.extend(inline_tests_rule(&sources));
    violations.extend(env_names_rule(&sources));
    violations.extend(one_path_rule(&sources));
    violations.extend(allow_reasons_rule(&sources));
    assert!(
        violations.is_empty(),
        "repository source gates failed:\n{}",
        violations.join("\n")
    );
}

fn fake(relative: &str, content: &str) -> SourceFile {
    SourceFile {
        relative: PathBuf::from(relative),
        content: content.to_string(),
    }
}

#[test]
fn one_path_rule_reports_a_second_path_and_keeps_a_facade() {
    let root = fake(
        "crates/x/src/lib.rs",
        "pub mod open;\nmod hidden;\npub use open::Item;\npub use hidden::{Other, More as Alias};\npub use aidp_util::env;\n",
    );
    let open = fake("crates/x/src/open.rs", "pub struct Item;\n");
    let found = one_path_rule(&[root, open]);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("aidp_util::env"));
    assert!(found[1].contains("open::Item"));
}

#[test]
fn boundary_rule_reports_a_read_outside_the_repository() {
    let root = Path::new("/repo");
    let include = |path: &str| format!("{INCLUDE_MACRO}(\"{path}\")");
    let outside = fake("crates/x/src/a.rs", &include("../../../../outside.txt"));
    let foreign = fake("crates/x/src/b.rs", &include("../../../SKILL.md"));
    let inside = fake("crates/x/src/c.rs", &include("../fixtures/ok.txt"));
    let found = boundary_rule(root, &[outside, foreign, inside]);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|line| line.starts_with("[boundary]")));
}

#[test]
fn panic_net_rule_reports_a_forbidden_fragment_and_keeps_exemptions() {
    let forbidden = FORBIDDEN_PANIC_NET_FRAGMENTS[0];
    let production = fake("crates/x/src/lib.rs", forbidden);
    let integration = fake("crates/x/tests/a.rs", forbidden);
    let unit = fake("crates/x/tests/unit/a.rs", forbidden);
    let harness = fake("crates/aidp-testkit/src/lib.rs", forbidden);
    let supervisor = fake("crates/aidp-gateway-base/src/threads.rs", forbidden);
    let found = panic_net_rule(&[production, integration, unit, harness, supervisor]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("crates/x/src/lib.rs") || found[0].contains("crates\\x\\src\\lib.rs")
    );
}

#[test]
fn panic_gate_exempts_only_test_directories_at_crate_level() {
    let crates_dir = Path::new("crates");
    let exempt = |path: &str| is_exempt_from_panic_gate(crates_dir, Path::new(path));
    assert!(exempt("crates/x/tests/unit/a.rs"));
    assert!(exempt("crates/x/tests/a.rs"));
    assert!(!exempt("crates/x/src/lib.rs"));
    assert!(!exempt("crates/x/src/deep/tests/a.rs"));
}

#[test]
fn impure_calls_rule_reports_a_call_outside_the_port_files() {
    let offender = fake(
        "crates/aidp-core/src/run.rs",
        "fn a() {\n    Utc::now();\n}\n",
    );
    let owner = fake("crates/aidp-core/src/clock.rs", "Utc::now();");
    let in_tests = fake(
        "crates/aidp-core/src/run.rs",
        "fn a() {}\n#[cfg(test)]\nmod t { fn b() { Utc::now(); } }\n",
    );
    let elsewhere = fake("crates/aidp-cli/src/main.rs", "Utc::now();");
    let found = raw_call_rule(
        &[offender, owner, in_tests, elsewhere],
        &RAW_WALL_CLOCK,
        &["crates/aidp-core/src/clock.rs"],
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].contains("crates/aidp-core/src/run.rs"),
        "{found:?}"
    );
    assert!(
        found[1].contains("crates/aidp-cli/src/main.rs"),
        "{found:?}"
    );
}

#[test]
fn a_test_only_item_does_not_hide_the_code_after_it() {
    let sources = [fake(
        "crates/aidp-core/src/run.rs",
        "#[cfg(test)]
use a::{
    b,
};
impl A {
    #[cfg(test)]
    fn t() {
        Utc::now();
    }
    fn p() {
        Utc::now();
    }
}
",
    )];
    let production = production_slice(&sources[0].content);
    let lines: Vec<usize> = production
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("Utc::now"))
        .map(|(index, _)| index + 1)
        .collect();
    assert_eq!(lines, [11], "{production}");
    assert_eq!(raw_call_rule(&sources, &RAW_WALL_CLOCK, &[]).len(), 1);
}

#[test]
fn port_traits_rule_reports_a_missing_declaration_and_too_few_impls() {
    let mut sources = vec![
        fake(
            "crates/a/src/clock.rs",
            "pub trait Clock {}\nimpl Clock for A {}",
        ),
        fake("crates/a/src/id.rs", "pub trait IdGen {}"),
        fake(
            "crates/a/src/process_runner.rs",
            "pub trait ProcessRunner {}",
        ),
    ];
    let found = port_traits_rule(&sources);
    assert_eq!(found.len(), 4, "{found:?}");
    assert!(found
        .iter()
        .any(|line| line.contains("trait Git not declared")));
    sources.push(fake("crates/b/src/x.rs", "impl Clock for B {}"));
    let after = port_traits_rule(&sources);
    assert_eq!(after.len(), 3, "{after:?}");
}

#[test]
fn ureq_rule_reports_a_free_function_and_excludes_only_crate_level_unit_tests() {
    let call = format!("{}\n", FORBIDDEN_UREQ_CALLS[0]);
    let production = fake("crates/x/src/b.rs", &call);
    let nested = fake("crates/x/src/inner/tests/c.rs", &call);
    let unit = fake("crates/x/tests/unit/a.rs", &call);
    let integration = fake("crates/x/tests/d.rs", &call);
    let found = ureq_rule(&[production, nested, unit, integration]);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found
        .iter()
        .all(|line| line.starts_with("[ureq-free-functions]")));
}

#[test]
fn provider_isolation_rule_reports_a_gateway_file_outside_the_allowlist() {
    let import = format!("use {}::claude_provider;\n", PROVIDER_CRATES[0]);
    let gemini_import = format!("use {}::gemini_provider;\n", PROVIDER_CRATES[1]);
    let registry = fake(
        PROVIDER_CRATE_ALLOWLIST[0],
        &format!("{import}{gemini_import}"),
    );
    let session_layer = fake("crates/aidp-gateway/src/sessions.rs", &import);
    let gemini_session_layer = fake("crates/aidp-gateway/src/launcher.rs", &gemini_import);
    let base_layer = fake("crates/aidp-gateway-base/src/bus.rs", &import);
    let moved_session_layer = fake("crates/aidp-gateway-sessions/src/sessions.rs", &import);
    let moved_run_layer = fake("crates/aidp-gateway-runs/src/launcher.rs", &import);
    let moved_flow_layer = fake("crates/aidp-gateway-flows/src/prs.rs", &import);
    let cli_command = fake("crates/aidp-cli/src/commands/memory_hook.rs", &import);
    let gemini_cli_command = fake("crates/aidp-cli/src/commands/agents.rs", &gemini_import);
    let integration_test = fake("crates/aidp-gateway/tests/mcp_providers.rs", &import);
    let found = provider_isolation_rule(&[
        registry,
        session_layer,
        gemini_session_layer,
        base_layer,
        moved_session_layer,
        moved_run_layer,
        moved_flow_layer,
        cli_command,
        gemini_cli_command,
        integration_test,
    ]);
    assert_eq!(
        found,
        vec![
            "[provider-isolation] crates/aidp-gateway/src/sessions.rs".to_string(),
            "[provider-isolation] crates/aidp-gateway/src/launcher.rs".to_string(),
            "[provider-isolation] crates/aidp-gateway-base/src/bus.rs".to_string(),
            "[provider-isolation] crates/aidp-gateway-sessions/src/sessions.rs".to_string(),
            "[provider-isolation] crates/aidp-gateway-runs/src/launcher.rs".to_string(),
            "[provider-isolation] crates/aidp-gateway-flows/src/prs.rs".to_string(),
            "[provider-isolation] crates/aidp-cli/src/commands/memory_hook.rs".to_string(),
            "[provider-isolation] crates/aidp-cli/src/commands/agents.rs".to_string()
        ]
    );
}

#[test]
fn provider_literals_rule_reports_a_neutral_file_outside_the_allowlist() {
    let literal = format!("let dir = \"{}/agents\";\n", PROVIDER_LITERALS[0]);
    let allowed = fake(PROVIDER_LITERAL_ALLOWLIST[0], &literal);
    let neutral = fake("crates/aidp-cli/src/commands/doctor.rs", &literal);
    let provider = fake(
        "crates/aidp-provider-claude/src/claude_provider.rs",
        &literal,
    );
    let flows = fake("crates/aidp-flows/src/policy/parse.rs", &literal);
    let clean = fake("crates/aidp-core/src/lib.rs", "pub fn f() {}\n");
    assert_eq!(
        provider_literals_rule(&[allowed, neutral, provider, flows, clean]),
        vec![
            "[provider-literals] crates/aidp-cli/src/commands/doctor.rs".to_string(),
            "[provider-literals] crates/aidp-flows/src/policy/parse.rs".to_string(),
        ]
    );
}

#[test]
fn http_routes_rule_accepts_only_the_recorded_count() {
    let router = [fake(
        HTTP_ROUTER,
        "(Method::Get, [\"a\"]) => x,
(
    Method::Post,
    [\"b\"],
) => y,
#[cfg(test)]
(Method::Get, z)",
    )];
    assert!(http_routes_rule(&router, 2).is_empty());
    assert!(http_routes_rule(&router, 1)[0].contains("module of its domain"));
    assert!(http_routes_rule(&router, 3)[0].contains("lower HTTP_ROUTER_ROUTES"));
}

#[test]
fn process_launch_rule_reports_a_new_launcher_and_a_stale_exception() {
    let known = "crates/aidp-core/src/known.rs";
    let sources = [
        fake(known, "fn a() { Command::new(PROGRAM); }"),
        fake("crates/aidp-core/src/doc.rs", "/// `Command::new(\"x\")`"),
    ];
    let launch = |sources: &[SourceFile], allowed: &[&str]| {
        raw_call_rule(sources, &RAW_PROCESS_LAUNCH, allowed).len()
    };
    assert_eq!(launch(&sources, &[known]), 0);
    assert_eq!(launch(&sources, &[]), 1);
    assert_eq!(launch(&sources[1..], &[known]), 1);
}

#[test]
fn every_raw_call_rule_reports_a_planted_call() {
    let planted: &[(&RawCall, &str)] = &[
        (&RAW_PROCESS_LAUNCH, "Command::from(inner)"),
        (
            &RAW_PROCESS_LAUNCH,
            "use std::process::Command as Launcher;",
        ),
        (&RAW_UREQ_AGENT, "ureq::AgentBuilder::new().build()"),
        (&RAW_FS_WRITE, "std::fs::rename(a, b)"),
        (&RAW_WALL_CLOCK, "SystemTime::now()"),
        (&RAW_THREAD_SLEEP, "use std::thread::{self, sleep};"),
        (&RAW_THREAD_SPAWN, "std::thread::spawn(work)"),
        (&RAW_MUTEX_LOCK, "state.lock()"),
        (&RAW_RFC3339, "stamp.to_rfc3339()"),
        (&RAW_ENV_READ, "std::env::var_os(name)"),
    ];
    for (call, code) in planted {
        let sources = [fake("crates/x/src/a.rs", code)];
        let found = raw_call_rule(&sources, call, &[]);
        assert_eq!(found.len(), 1, "{code}: {found:?}");
    }
    for call in RAW_CALLS {
        assert!(
            planted.iter().any(|(known, _)| known.name == call.name),
            "no planted call for {}",
            call.name
        );
    }
}

#[test]
fn test_process_rule_reports_a_launch_in_tests_only() {
    let launch = "fn a() {}\nfn b() { Command::new(PROGRAM); }\n";
    let sources = [
        fake("crates/x/tests/a.rs", launch),
        fake("crates/x/tests/unit/b.rs", launch),
        fake("crates/aidp-testkit/src/c.rs", launch),
        fake(
            "crates/x/src/d.rs",
            &format!("{TEST_MODULE_MARKER}\nmod t {{\nfn b() {{ Command::new(PROGRAM); }}\n}}\n"),
        ),
        fake("crates/x/src/e.rs", launch),
        fake("crates/x/tests/f.rs", "/// `Command::new(PROGRAM)`\n"),
    ];
    let found = test_process_rule(&sources);
    assert_eq!(found.len(), 4, "{found:?}");
    assert!(found[0].contains(":2:"), "{found:?}");
    assert!(found[3].contains(":3:"), "{found:?}");
}

#[test]
fn crate_boundary_rule_reports_a_workspace_dependency_outside_the_list() {
    let manifest = "[package]
name = \"aidp-flows\"
[dependencies]
serde.workspace = true
aidp-fsm = { path = \"../aidp-fsm\" }
aidp-fsm-extra.workspace = true
aidp-core = { path = \"../aidp-core\" }
";
    assert_eq!(
        crate_boundary_rule("aidp-flows", manifest, &["aidp-fsm"]),
        vec![
            "[crate-boundaries] aidp-flows: aidp-fsm-extra.workspace = true".to_string(),
            "[crate-boundaries] aidp-flows: aidp-core = { path = \"../aidp-core\" }".to_string(),
        ]
    );
}

#[test]
fn inline_tests_rule_reports_a_module_body_but_not_an_attached_file() {
    let inline = "fn a() {}\n#[cfg(test)]\nmod tests {}\n";
    let decorated = "#[cfg(all(test, windows))]\n#[allow(dead_code)]\npub(crate) mod fakes {\n}\n";
    let attached = "#[cfg(test)]\n#[path = \"../tests/unit/a_tests.rs\"]\nmod tests;\n";
    let item = "#[cfg(test)]\nfn helper() {}\nmod real {}\n";
    let found = inline_tests_rule(&[
        fake("crates/x/src/a.rs", inline),
        fake("crates/x/src/b.rs", decorated),
        fake("crates/x/src/c.rs", attached),
        fake("crates/x/src/d.rs", item),
        fake("crates/x/tests/common/mod.rs", inline),
    ]);
    assert_eq!(
        found,
        vec![
            "[inline-tests] crates/x/src/a.rs:2: move the test module to tests/unit/".to_string(),
            "[inline-tests] crates/x/src/b.rs:1: move the test module to tests/unit/".to_string(),
        ]
    );
}

#[test]
fn env_names_rule_reports_a_name_outside_the_registry() {
    let sources = [
        fake(
            "crates/aidp-util/src/env.rs",
            "const A: &str = \"AIDP_RUN\";\n",
        ),
        fake(
            "crates/aidp-cli/src/a.rs",
            "const B: &str = \"AIDP_LOG\";\n",
        ),
        fake(
            "crates/aidp-cli/src/b.rs",
            "const P: &str = \"AIDP_MCP_VALUE_\";\n",
        ),
    ];
    assert_eq!(
        env_names_rule(&sources),
        [violation_line(
            RULE_ENV_NAMES,
            format!(
                "{}:1: spells \"AIDP_LOG\"",
                Path::new("crates/aidp-cli/src/a.rs").display()
            )
        )]
    );
}

#[test]
fn allow_reasons_rule_reports_an_allow_without_a_reason() {
    let content = "#[allow(clippy::a)]
fn a() {}
#![allow(
    dead_code
)]
#[cfg_attr(windows, allow(unused))]
#[allow(clippy::b, reason = \"why (b)\")]
/// `#[allow(x)]`
#[cfg(test)]
#[allow(dead_code)]
fn t() {}
";
    let found = allow_reasons_rule(&[fake("crates/x/src/a.rs", content)]);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found[0].contains(":1:"), "{found:?}");
    assert!(found[1].contains(":3:"), "{found:?}");
    assert!(found[2].contains(":6:"), "{found:?}");
}

#[test]
fn unlisted_crates_rule_reports_a_crate_without_an_entry() {
    let sources = [
        fake("crates/aidp-util/src/lib.rs", ""),
        fake("crates/aidp-new/src/lib.rs", ""),
    ];
    let found = unlisted_crates_rule(&sources, CRATE_BOUNDARIES);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("aidp-new"), "{found:?}");
}

#[test]
fn provider_literals_rule_covers_the_gateway_and_unity() {
    let literal = format!("let dir = \"{}\";\n", PROVIDER_LITERALS[0]);
    let sources = [
        fake("crates/aidp-gateway/src/planted.rs", &literal),
        fake("crates/aidp-unity/src/planted.rs", &literal),
    ];
    assert_eq!(provider_literals_rule(&sources).len(), 2);
}
