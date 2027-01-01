# AGENTS.md — aidp

Essential rules only. The development reference (layout, formatting, local gate, fast test loop,
test levels, versions) is [docs/development.md](docs/development.md); its `§` numbers are the ones
cited below.

## What this repo is

`aidp` (Rust, the cargo workspace in `src/aidp`) compiles a YAML pipeline into a
deterministic JavaScript script run by Claude Code's `Workflow` tool, and runs the gateway daemon,
the local tickets and the flows. It is the harness of a solo Unity game
([docs/PLAN-GAMEDEV.md](docs/PLAN-GAMEDEV.md)). The pipelines themselves, the sub-agents and the
driver procedure are the skill, in `skill/` of the same monorepo; the binary reads it
through `AIDP_SKILL_ROOT`. End-to-end tests live in `src/aidp-e2e`.

| Path | Holds |
|---|---|
| `crates/` | `aidp-cli` (only crate that parses args and prints), `aidp-core`, `aidp-gateway` (daemon) over its layers `aidp-gateway-base` < `-sessions` < `-runs` < `-flows`, `aidp-integrations`, `aidp-tickets`, `aidp-memory` (RAG + memory), `aidp-flows` (pure), `aidp-agents` (leaf), `aidp-api-types` (shared wire types), `aidp-daemon-client` (how another process reaches the daemon), `aidp-fsm` (`Machine` trait), `aidp-state` (the SQLite database), `aidp-unity` (Unity test runs and editor readiness), `aidp-util` (leaf helpers), `aidp-provider-stdio` (base of the one-process-per-message providers), `aidp-provider-claude` (Claude Code provider), `aidp-provider-gemini` (Gemini CLI provider), `aidp-provider-antigravity` (Antigravity CLI provider), `aidp-provider-hermes` (Hermes Agent CLI provider), `aidp-testkit` (dev only), `aidp-workspace-hack` (cargo hakari) |
| `schema/` | JSON schemas `aidp` embeds and validates against |
| `fixtures/` | Test inputs: the frozen skill (`skill/`), mock answers (`mocks/`), template inputs |
| `scripts/`, `bootstrap.*` | Toolchain on D: (`setup-gamedev-toolchain.ps1`); build, install into `AIDP_INSTALL_DIR` (`D:\AIDP\bin`), PATH |
| `docs/` | `PLAN-GAMEDEV.md`, `development.md`, `gateway-api.md`, `tickets.md`, `flows.md`, `approvals.md`, `providers.md`, `run-state.md`, `legacy-archive.md`, `native-execution.md`, `state-machines.md`, `exit-codes.md`, `memory.md`, `doctor.md`, `adr/` |

## Rust commands

Run from `src/aidp`.

- Check with `cargo check -p <crate>`; never build the whole workspace locally, CI does it.
- Test with `cargo nextest run -p <crate> [-E 'test(<filter>)']`. A crate's integration tests are
  one binary: `--test integration -E 'test(/^<file>::/)'`.
- Unit vs integration: a unit test does no real I/O outside its own temp workspace (no
  process, port, network or git repository). An integration test runs a whole path with every
  external input mocked: the frozen skill under `fixtures/skill`, a temporary vault, the in-process
  mock servers of `fixtures/mocks`, in-code fakes of `git`/`claude`. Integration tests are every integration binary
  (`tests/*.rs`) and every test named `it_<name>`. `cargo nextest run` skips them; run them with
  `-P integration` (e.g. `cargo nextest run -p aidp-gateway -P integration -E 'test(/^concurrency::/)'`),
  all with `-P ci`. A new integration test goes at the root of the crate's `tests/` (a module of
  `tests/integration.rs`), never in `tests/unit/`. The `it_` prefix only marks existing
  unit-mounted tests not yet moved there.
- No test starts an external program, real or fake (`git`, `gh`, `claude`, `node`, Unity): mock it in
  the test code through its port (`Git`, `ProcessRunner`...). No exception to check the real tool:
  that is done by running the application. Tests that still do are to be migrated, never copied.
- No test reads the real skill, the real vault or a file outside the repository:
  `repository_sources_respect_every_gate` fails otherwise. Tests take templates from `aidp_testkit::fixtures`
  (§5).
- A sub-agent that writes code runs no cargo command: the agent that started it compiles and tests
  once, on the merged result. Several agents building the same change saturate the machine.
- Before declaring done, on the crates you changed only: `cargo fmt --all -- --check`,
  `cargo clippy -p <crate> --all-targets --all-features -- -D warnings`,
  `cargo nextest run -p <crate>` and `cargo nextest run -p <crate> -P integration`. On the workspace
  crates that list one of them in their `Cargo.toml`, `cargo check -p <crate> --all-targets` is
  enough: CI runs their tests. After a schema or
  emitter change, also run `cargo run -p aidp-cli -- validate --all` with `AIDP_SKILL_ROOT` pointing
  at `skill/`. CI runs the full workspace gate on every PR that touches `src/aidp`; wait for it to be
  green before merging.
- Each checkout and worktree builds into its own `target/`. Never set or override `CARGO_TARGET_DIR`
  to a directory shared with another checkout: sessions block on its lock and rebuild each other's work.
- Thread counts come from `.config/nextest.toml` (`num-cpus` test threads) and
  `.cargo/config.toml` (8 jobs): never pass `--test-threads`, `-j`, `--jobs`, `NEXTEST_TEST_THREADS`
  or `RUST_TEST_THREADS`.
- Tests run through `cargo nextest` only; plain `cargo test` is for `--doc`.
- Never run two cargo commands at once on one target directory.
- Never `cargo build --release` to check a change (thin LTO, one codegen unit: minutes).
  The installed `aidp` (`D:\AIDP\bin`, `AIDP_INSTALL_DIR`) is refreshed only by `bootstrap.ps1`.
- Search with `rg` or the Grep tool, never `grep -r`: it walks `target/`.
- After adding or changing a dependency: `cargo hakari generate && cargo hakari manage-deps`.
- A new `tests/<name>.rs` needs a `mod <name>;` line in that crate's `tests/integration.rs`
  (`autotests = false`); a guard test fails otherwise.
- Never delete or loosen `rustfmt.toml`, `.cargo/config.toml` or `.config/hakari.toml`. Why each
  exists: §2, §4.

## Code conventions (enforced in review)

- No new `//` comment: `///` or `//!` docs only, two lines at most.
- No ticket or PR references (`LOC-xx`, `#nn`) in code or docs.
- A constant only for a value used in several files or with a domain meaning. It lives in the crate's
  `src/models/constants/`, one file per concept.
- JSON keys are serde fields: a struct, never a hand-built `json!{}` or a key constant.
- One type per file: enums (closed sets) in `src/models/enums/`, structs in `src/models/`, named after the type.
  Reuse an existing type before creating one.
- No blocking size limit on files or functions. Clippy lints are enabled one at a time; an exception is
  `#[expect(lint, reason = "...")]`.
- Typed errors: no new `anyhow` or `Result<_, String>`.
- One public path per item: a crate root or a `mod.rs` may re-export its private modules, and nothing re-exports an item that already has a public path.
- Explicit names everywhere, emitted JavaScript included (`reply`, `promptText`, not `r`, `p`).
- Unit tests: `tests/unit/<file>_tests.rs`, attached with
  `#[cfg(test)] #[path = "../tests/unit/<file>_tests.rs"] mod tests;`. Never an inline test module.
- Test YAML lives in `tests/fixtures/<topic>/`, loaded with `include_str!`.
- Assert exact statuses and codes (never `>= 500`).
- `unsafe` is forbidden (`unsafe_code = "forbid"` in the workspace lints).
- Logs go through `tracing` to stderr. Stdout is the machine contract (bare `run_id`, bare script
  path, JSON).

## Shared pieces: use them, do not write another

- Text, dates, URLs, home folder, frontmatter, env variable and folder names: `aidp-util`. Comparing or spelling a path (`path_key`, `same_path`, `to_forward_slashes`): `aidp_util::paths`.
- Locks: `aidp_util::sync`, which recovers a poisoned lock; clippy bans `Mutex::lock` and `RwLock::read`/`write` elsewhere.
- Write a file atomically or read one with a size cap: `aidp_util::fs`; read text of any encoding: `aidp_util::text::read_text_file`.
- A closed set with labels: `aidp_util::string_enum!`, refused label `UnknownVariant`.
- A typed error above the gateway base keeps its kind through `anyhow`: `aidp_util::carried_error::CarriedError`.
- SHA-256: `aidp_util::hash`. Safe identifier or path segment: `aidp_util::identifier`.
- A slug, a safe file name, a free numbered path, a path from parts or confined to a root: `aidp_util::{slug, file_names, first_free, join_parts, confined_file}`.
- JSON as ASCII, deep merge, a model's JSON reply, truthiness: `aidp_util::{ascii_json, json_merge, json_reply, truth}`.
- Program names: `aidp_util::programs`. HTTP header names: `aidp_util::http`. Masking a secret: `aidp_util::redaction`.
- A gateway store that cannot be read or written: `aidp_gateway_base::models::enums::store_error::StoreError`.
- A GitHub repository or pull request written as text: `aidp_util::repo_slug::RepoSlug`, `aidp_util::pr_reference`.
- Time, ids, git, processes: the ports of `aidp_core::{clock, id, git, process_runner}`; no runner at hand: `aidp_core::host_runner::current()`.
- Run a command with a time limit: `aidp_core::bounded_process`; call `git` or `gh`: `aidp_core::tool_client`.
- A failure with an HTTP status and an exit code: `aidp_core::DomainError`. State of a run: `RunStatus`.
- HTTP agent: `aidp_gateway::net::{agent, long_agent}`.
- A sleep that stops at shutdown: `aidp_gateway_base::shutdown::Shutdown::sleep`.
- The address and bearer of the daemon: `aidp_daemon_client`.
- The SQLite state, its migrations and metadata: `aidp_state`.
- Test fakes, waits and file helpers: `aidp_testkit`.
- A list saved by a daemon command: `aidp_gateway_base::store::save_document`.
- A JSON file of the daemon: `JsonStore`. A CLI argument with a closed list of values: `Choices`.
- A new HTTP route goes in the module of its domain, `aidp-gateway/src/http/<domain>.rs`; `http.rs` only dispatches.
- A type the Studio reads is generated from Rust, never copied by hand:
  `AIDP_UPDATE_TS=1 cargo test -p aidp-api-types -p aidp-unity -p aidp-gateway ts_bindings`.
- A CLI provider that runs one process per message implements `StdioDialect` (`aidp-provider-stdio`).

## Invariants the gate checks

- No `clap` in `aidp-integrations`, `aidp-gateway`, its four layers, `aidp-tickets`; no `derive(Subcommand)` there.
- `aidp-flows` depends on none of `clap`, `aidp-core`, `aidp-integrations`; the leaf `aidp-fsm` (the `Machine` trait) is allowed.
- No `tokio` in the dependency tree (`cargo tree -i tokio` prints nothing). `deny.toml` bans it, and `clap` outside `aidp-cli`.
- `cargo deny check` and `cargo hakari verify` pass. Copied blocks stay under the ceilings of `.jscpd.json` and, for the tests directories, `.jscpd.tests.json`.
- `aidp-util` depends on no other workspace crate; `aidp-agents` only on `aidp-util` and `aidp-api-types`; `aidp-flows` only on `aidp-fsm`, `aidp-api-types` and `aidp-util`. `aidp-provider-claude`, `aidp-provider-gemini`, `aidp-provider-antigravity` and `aidp-provider-hermes` implement its traits, never depend on `aidp-gateway` nor on each other (`aidp-provider-stdio` is a shared base); in the gateway and the cli only `builtin_providers.rs` and the allowlist of `repository_sources_respect_every_gate` name them.
- Every crate inherits workspace lints and has `license.workspace = true`.

## Changing schemas or behavior

- An emitter change shifts the emitted prompts: regenerate the goldens with
  `AIDP_UPDATE_GOLDEN=1 cargo nextest run -p aidp-core --lib -E 'test(golden)'` and read the diff.
- A new stage or settings field needs its `schema/*.json` entry, its emitter branch and a test.
- A change the skill can depend on bumps the workspace version; the skill then raises
  `min_aidp_version` once that binary is installed (§6).
- A behavior change the driver can see needs its doc update here (`docs/`) and, in the same PR, the
  matching change in `skill/` (`SKILL.md`, `docs/agents-reference.md`, `USER-GUIDE.md`).

## Git

- Work on a branch, then merge it into `main`; never commit to `main` directly.
- CI (`.github/workflows/ci.yml`) runs the gate on every PR and must be green before merging. Tests that only exist on Windows are named `windows_*` (nextest profile `windows`).
- Commit messages follow Conventional Commits.
