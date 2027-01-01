# Developing aidp

This repository holds `aidp`: the Rust workspace, the JSON schemas it embeds, the install scripts and
the docs of the gateway, tickets, flows and providers. It is the harness of a solo Unity game
([PLAN-GAMEDEV.md](PLAN-GAMEDEV.md)). Two other local repositories complete it, all on drive D:

| Repository | Holds |
|---|---|
| this one, `D:\AIDP\src\aidp` | the `aidp` binary and its contracts |
| `D:\AIDP\skill` | the Claude Code skill: templates, agents, commands, hooks, `SKILL.md` and its reference |
| `D:\AIDP\src\aidp-e2e` | end-to-end tests: the installed binary against the real skill, no mock |

The binary reads the skill through `AIDP_SKILL_ROOT`, else `~/.claude/skills/ai-dev-pipeline-v7`.
Nothing in this repository reads the skill at build or test time.

## 1. Layout

The workspace is `src/aidp`; every cargo command runs from there. The table of crates and folders is in
[AGENTS.md](../AGENTS.md).

## 2. Formatting (`rustfmt.toml`)

`rustfmt.toml` must not be deleted: it pins `edition = "2021"` to match the workspace `Cargo.toml`, so that
`cargo fmt --all -- --check` gives the same result everywhere. The default `max_width` applies.

## 3. The gate: CI and local

CI is `.github/workflows/ci.yml`. It runs on every pull request, weekly on `main` (which keeps the Rust cache) and
on demand. On a pull request, jobs run for the parts it touches (`src/aidp`, `src/aidp-studio`).

| Job | Runs |
|---|---|
| `rust-linux` | fmt, clippy, `cargo nextest run --workspace -P ci`, doc-tests, `cargo hakari verify`, `cargo deny check`, `aidp validate --all` |
| `rust-windows` | `cargo nextest run -P windows` on `aidp-cli`, `aidp-core`, `aidp-gateway`, `aidp-gateway-runs` |
| `duplicates` | `jscpd` on `src` and on its tests directories, with the ceilings of `.jscpd.json` and `.jscpd.tests.json` |
| `studio` | typecheck, lint, build and tests of `src/aidp-studio` |
| `hakari` | Dependabot pull requests: regenerates `aidp-workspace-hack` |
| `local` | the same checks on the owner's Windows PC when the variable `CI_LOCAL` is `true` (`scripts/ci-local.ps1 on`, from the repository root); the other jobs are skipped |

CI sets `AIDP_SKILL_ROOT` to `src/aidp/fixtures/skill`.

The toolchain is pinned by `rust-toolchain.toml` to `1.95.0` (on D: `1.95.0-x86_64-pc-windows-gnu`, installed by
`scripts/setup-gamedev-toolchain.ps1`), and `Cargo.toml` declares the MSRV `rust-version = "1.95"`.

The same gate, from `src/aidp`:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo hakari generate --diff && cargo hakari manage-deps --dry-run && cargo hakari verify
cargo nextest run --workspace -P ci
cargo test --workspace --doc
cargo deny check
AIDP_SKILL_ROOT="$PWD/fixtures/skill" cargo run -p aidp-cli -- validate --all
```

The toolchain script installs `cargo-nextest`. The other tools are installed once, into `CARGO_HOME`, on drive D:

```bash
cargo install cargo-deny
cargo install cargo-hakari --locked
```

nextest does not run doc-tests, hence the separate `cargo test --workspace --doc`.

`tokio` must stay out of the dependency tree: `cargo tree -i tokio` must print no match.

`cargo deny check` bans `tokio`, and `clap` outside `aidp-cli`. The gate keeps `clap` out of the library crates `aidp-tickets`, `aidp-gateway`, `aidp-gateway-base`, `aidp-gateway-sessions`, `aidp-gateway-runs`, `aidp-gateway-flows` and `aidp-integrations` (only `aidp-cli` parses arguments and prints), and `aidp-flows` pure. To check by hand, each command below reports no match:

```bash
cargo tree -p aidp-integrations -p aidp-gateway -p aidp-gateway-base -p aidp-gateway-sessions -p aidp-gateway-runs -p aidp-gateway-flows -p aidp-tickets -i clap -e normal
cargo tree -p aidp-flows -i clap -e normal
cargo tree -p aidp-flows -i aidp-core -e normal
cargo tree -p aidp-flows -i aidp-integrations -e normal
grep -rn 'derive(Subcommand' crates/aidp-integrations crates/aidp-gateway crates/aidp-gateway-base crates/aidp-gateway-sessions crates/aidp-gateway-runs crates/aidp-gateway-flows crates/aidp-tickets
```

`unsafe_code = "forbid"` is the workspace default for every crate.

Test and logging conventions have these deliberate exceptions. Most unit tests live in `tests/unit/<module>_tests.rs`, attached from the source file with `#[path]`, and the files at a crate's `tests/` root (`aidp-cli`'s `it_*.rs` included) are modules of one `integration` binary per crate, declared in `tests/integration.rs` under `autotests = false` (§4). A new integration file is one more `mod` line there, not a new binary. No test lives under `src/`: fixtures of a unit test sit in `tests/unit/fixtures/`, and a test binary of its own (`pr_routes.rs`, `pr_detail_http.rs`, `it_gh_pr_status.rs`) sits at the root of `tests/` with a `[[test]]` entry in `Cargo.toml`. Logging goes through `tracing` with the default `module_path!()` target; only `aidp-cli`'s `main.rs` sets a `LOG_TARGET`, because the binary crate name differs from the library module path.

## 4. Building and running tests fast while developing

Commands, from `src/aidp`:

- Check with `cargo check -p <crate>`; it skips codegen and linking. Build the whole workspace only at the end.
- Test the crate you changed: `cargo nextest run -p <crate>`. Narrow further with `--test integration -E 'test(/^run_fs_reconcile::/)'` or `--lib -E 'test(<name>)'`.
- Run `cargo nextest run --workspace` and `cargo test --workspace --doc` once, at the end, never in a loop. Plain `cargo test` works but is slower, and it runs a crate's integration tests as threads of one process (see below).
- Never run two cargo commands at once on the same target directory: they block on its lock. Each checkout and worktree uses its own `target/`: `scripts/setup-gamedev-toolchain.ps1` removes the user variable `CARGO_TARGET_DIR` because a shared target made sessions block on its lock and rebuild everything each time another one built. Never set it to a shared directory.
- `concurrency_background::scenario_10_scheduler_never_overlaps_one_automation` is `#[ignore]` (about 2 min waiting for cron boundaries). Run it with `cargo nextest run -p aidp-gateway --test concurrency_background --run-ignored only --profile ci`, only when touching the automation scheduler.

What makes it fast, and what must stay true:

- **One integration test binary per crate.** One binary per file would link the whole dependency graph each time, so the `tests/*.rs` files are modules of `tests/integration.rs` (`autotests = false`, explicit `[[test]]` entries). Shared helpers are `mod common;` in `integration.rs` and `use crate::common;` in each file. insta snapshot names carry an `integration__` prefix. Files that call `std::env::set_var` behind a file-local lock keep a binary of their own, since a lock cannot isolate them from other files in one process: `clock_ports`, `invalid_prices_reconcile`, `ledger_error_reconcile`, `run_fs_vault`, `vault_resolve_global` (`aidp-core`). `concurrency_background` (`aidp-gateway`) keeps its own too, for the command above. Tests that change the environment through `aidp_testkit::EnvGuard` share its process-wide lock and can be merged. nextest runs every test in a process of its own, so env changes never leak there.
- **`aidp-workspace-hack`** (managed by `cargo hakari`, config in `.config/hakari.toml`) pins one feature set per third-party dependency. Without it, `-p aidp-tickets` and `--workspace` compiled `log`, `tracing-core`, `jsonschema` or `rustls` with different features, so every switch rebuilt them. After adding or changing a dependency, run `cargo hakari generate && cargo hakari manage-deps`; `cargo hakari verify` fails on a stale hack. clap is excluded so the library crates keep no clap dependency, and `aidp-flows` / `aidp-agents` do not depend on the hack.
- **`aidp-testkit` does not depend on `aidp-integrations`**, so `aidp-core`'s tests no longer wait for `aidp-tickets` and `aidp-integrations` to compile. Boot the mock server with `aidp_integrations::mock::serve_on` directly.
- **Hermetic transcripts.** `.cargo/config.toml` sets `AIDP_CLAUDE_PROJECTS_DIR` to the empty `.cargo/test-claude-projects/` for every test run. Without it, in-process `reconcile` tests scanned the real `~/.claude/projects` (3 GB here). A test that needs transcripts sets the variable itself.
- **Dev profile.** `debug = "line-tables-only"` for the workspace and no debuginfo for dependencies keep `target/debug` small. Incremental compilation stays on for a short edit loop. Dependencies have no `opt-level`: the slow tests spend their time in `aidp-core` itself.
- **sccache, opt-in.** With `rustc-wrapper = "sccache"` in your own `~/.cargo/config.toml` (never in the repo: other machines do not have it), a new worktree reuses the dependencies another one compiled. `.cargo/config.toml` sets `SCCACHE_BASEDIRS` to the checkout, without which the cache keys hold the target path and nothing ever hits. The workspace crates themselves are incremental, which sccache does not cache.
- `.cargo/config.toml` sets `[build] jobs = 8`, so two sessions building at once leave the 16-core machine usable, caps `RUST_TEST_THREADS` at 4 for plain `cargo test` (doc-tests), and links with `rust-lld` on the Windows MSVC target.
- nextest concurrency is pinned to `num-cpus` (`.config/nextest.toml`); cargo builds are capped at 8 jobs (`.cargo/config.toml`). Do not pass thread flags or variables.
- No nextest test group caps the daemon-backed `aidp-gateway` tests: it would serialize the longest tests.
- On a network that intercepts TLS, `cargo install cargo-nextest` (or `cargo-hakari`) can fail with `CRYPT_E_NO_REVOCATION_CHECK`; the one-off workaround is `CARGO_HTTP_CHECK_REVOKE=false` on that command only.
- Tests that loop over templates run them on a bounded `std::thread::scope` pool: at most 4 workers, one temp workspace each, no environment mutation inside a worker. Failures are collected and reported in a single panic that lists every failing template.
- **Source rules live in one test**, `repository_sources_respect_every_gate`, which walks the repository once, reads files in parallel and reports every violation as `[rule] path:line`. Add a new rule there, not a new scanning test.
- **No inline test module** in a source under `src/`: it goes to `tests/unit/<file>_tests.rs`, attached with `#[path]` (rule `inline-tests`).
- **No test starts a program**, real or fake: `repository_sources_respect_every_gate` refuses it (rule `test-process`). Git answers from memory with `aidp_testkit::FakeGit`; a new git command needs its branch there. Other programs use a scripted `ProcessRunner`.
- **Code that receives no runner uses `aidp_core::host_runner::current()`**, never `OsProcessRunner`; a test replaces it with `host_runner::install`, for the whole process.
- **Never call `wait_for` while a run sits at a gate**: wait for the `WaitingGate` status instead.
- No cross-test cache is shared between these tests, because nextest runs each test in its own process.

## 5. Test levels

| Level | What it is | Where |
|---|---|---|
| Unit | One unit of code, inputs given by the test, no real I/O outside its own temp workspace | `tests/unit/<file>_tests.rs`, run by `cargo nextest run` |
| Integration | A whole path with every external input mocked: the frozen skill of `fixtures/skill`, a temp vault, `fixtures/mocks`, in-code fakes | each crate's `tests/*.rs` and every test named `it_<name>`, run by `cargo nextest run -P integration` |
| End to end | The same paths with no mock: the installed binary, the real skill, real tools | `D:\AIDP\src\aidp-e2e` |

No cargo test starts an external program, real or fake (`git`, `gh`, `claude`, `node`, Unity): it is slow and not
deterministic. The mock is written in Rust in the test, behind the port (`Git`, `ProcessRunner`...). There is no
exception and no separate test of the real tool: that is checked by running the application. A test with no other
purpose is deleted; tests that still start a program are to be migrated. Fix a flaky test at its cause, never by
lengthening a delay.

`AIDP_TEST_LAN=1` lets `crates/aidp-gateway/tests/access_guard.rs` bind the daemon to the machine's LAN IP. Off by default: each new test binary would otherwise trigger a Windows firewall prompt. Without it those tests skip with a message.

Tests reach `fixtures/` through `aidp_testkit::fixtures` (`skill_root()`, `templates_dir()`,
`template(id)`, `mocks_dir()`, `template_inputs()`), never through a relative path of their own.

`repository_sources_respect_every_gate` (`crates/aidp-core/tests/repository_source_gates.rs`) enforces this: every `include_str!`,
`include_bytes!`, `#[path]` and `CARGO_MANIFEST_DIR` path must stay inside the repository, and none
may name `templates`, `agents`, `commands`, `hooks`, `SKILL.md`, `USER-GUIDE.md` or `benchmark` at
the repository root.

`fixtures/skill` is a snapshot, not a mirror. Refresh it from the skill repository when a test needs
a template feature it lacks, in its own commit, then regenerate the goldens:
`AIDP_UPDATE_GOLDEN=1 cargo nextest run -p aidp-core --lib -E 'test(golden)'`.

## 6. Versions and compatibility with the skill

The workspace version (`[workspace.package] version` in `Cargo.toml`) is the version `aidp --version`
prints. Bump it in any change the skill can depend on: a new template field, stage kind, subcommand
or flag.

The skill's `SKILL.md` declares `min_aidp_version` in its frontmatter. `aidp doctor` reads it from
the resolved skill root and reports a binary older than it as a red `skill_compat` check. A skill
change that needs a new binary raises `min_aidp_version` once that binary is installed.

To ship a version: bump it on a branch, merge it into `main`, then run `bootstrap.ps1`, which builds
the release binary and installs it into `AIDP_INSTALL_DIR` (`D:\AIDP\bin`).

## Agents, commands and skills: one source

Agent personas, slash commands and skills are read from Claude's own directories
(`~/.claude/agents`, `~/.claude/commands`, `~/.claude/skills`), never from the skill root.
The skill root (`AIDP_SKILL_ROOT`) holds only the pipeline templates and flows.


## Testing on a copy of a vault

A copied `config.yaml` carries `github.repos`, `github.sync_minutes` and the label write-back of the original. Start the daemon and the CLI of a test copy with `AIDP_OFFLINE=1`: no `gh` process is spawned, `git push`, `git fetch` and `git pull` are refused, no label, comment, sync or PR action reaches GitHub, and the daemon logs `AIDP_OFFLINE is set: ...` once at startup. Also point `AIDP_GATEWAY_DIR` at a scratch state directory so the copy never shares the real database. On Windows, a `config.yaml` saved with a BOM or in UTF-16 is read normally; one that does not parse pauses the dispatcher and is left untouched (see `docs/tickets.md`, "Reading the file").

## Vendored tiny_http

`tiny_http` 0.12.0 (the daemon's HTTP server) is vendored in `vendor/tiny_http/` and wired in through `[patch.crates-io]` in the workspace `Cargo.toml`. It carries the patches `vendor/tiny_http/AIDP_PATCH.md` lists: the task-pool condition (its thread pool could leave an accepted connection without a worker thread while another connection held the only idle one, hanging that request), a lint allow, and the removed dev-dependencies. The bug, the changes and how to drop the patch are in that file. A path-patched crate is no longer matched by `cargo deny` advisories: watch the RUSTSEC entries for `tiny_http` by hand.
