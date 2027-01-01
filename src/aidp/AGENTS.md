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
| `crates/` | `aidp-cli` (only crate that parses args and prints), `aidp-core`, `aidp-gateway` (daemon) over its layers `aidp-gateway-base` < `-sessions` < `-runs` < `-flows` (each re-exported by the ones above), `aidp-integrations`, `aidp-tickets`, `aidp-memory` (RAG + memory), `aidp-flows` (pure), `aidp-agents` (leaf), `aidp-provider-claude` (Claude Code provider), `aidp-provider-gemini` (Gemini CLI provider), `aidp-provider-antigravity` (Antigravity CLI provider), `aidp-provider-hermes` (Hermes Agent CLI provider), `aidp-testkit` (dev only), `aidp-workspace-hack` (cargo hakari) |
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

- No `//` comments in new code: `///` or `//!` docs only, two lines at most.
- No ticket or PR references (`LOC-xx`, `#nn`) in code or docs.
- No magic strings: constants for file names, input names and expected values, tests included.
  Constants live in the crate's `src/models/constants/`, one file per concept, at the top of files.
- Closed sets are enums in `src/models/enums/`, one enum per file; one data struct per file in
  `src/models/`, named after the type. Reuse an existing type before creating one.
- Serialize request bodies from a serde struct, never a hand-built `json!{}`.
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
- Run a command with a time limit: `aidp_core::bounded_process`; call `git` or `gh`: `aidp_core::tool_client`.
- A failure with an HTTP status and an exit code: `aidp_core::DomainError`. State of a run: `RunStatus`.
- A JSON file of the daemon: `JsonStore`. A CLI argument with a closed list of values: `Choices`.
- A new HTTP route goes in the module of its domain, `aidp-gateway/src/http/<domain>.rs`; `http.rs` only dispatches.
- A type the Studio reads is generated from Rust, never copied by hand:
  `AIDP_UPDATE_TS=1 cargo test -p aidp-api-types -p aidp-unity -p aidp-gateway ts_bindings`.
- A CLI provider that runs one process per message implements `StdioDialect` (`aidp-provider-stdio`).

## Invariants the gate checks

- No `clap` in `aidp-integrations`, `aidp-gateway`, its four layers, `aidp-tickets`; no `derive(Subcommand)` there.
- `aidp-flows` depends on none of `clap`, `aidp-core`, `aidp-integrations`; the leaf `aidp-fsm` (the `Machine` trait) is allowed.
- No `tokio` in the dependency tree (`cargo tree -i tokio` prints nothing). `deny.toml` bans it, and `clap` outside `aidp-cli`.
- `cargo deny check` and `cargo hakari verify` pass. Copied blocks stay under the ceiling of `.jscpd.json`.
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
