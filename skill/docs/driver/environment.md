# Driver: environment, prerequisites, providers, gh verbs

Moved from `SKILL.md` "Prerequisites". Read before acting on a failing `aidp doctor` check, a provider error, or a `rtk aidp gh` PR verb.

## Prerequisites

`aidp` must be built (with the `workflow` subcommand) and on PATH: `D:\AIDP\bin\aidp.exe` in the gamedev
profile. Run `/pipeline-setup-gamedev-v7` if needed, then `/pipeline-doctor-v7`. The binary is built
from the **aidp repository** (`https://github.com/AlexisVuk/ai-dev-pipeline-v7`, checked out at
`AIDP_SRC`, `D:\AIDP\src\aidp`) with its toolchain on D:, then copied into `D:\AIDP\bin`. This skill
holds only the templates, agents, commands and hooks. A cargo build alone does not update the installed
copy, and `rtk cargo clean` never breaks a running session. In this skill, a `docs/` path other than
`docs/agents-reference.md`, and every `crates/` path, belongs to the aidp repository.
`rtk aidp doctor`'s `aidp_on_path` check fails (exit 6) when the first `aidp` on PATH is absent, a
`target/debug` or worktree build, a different binary from the running one, or older than the sources
(slugs `absent`, `target_build`, `mismatch`, `older_than_running`, `older_than_sources`); the fix is a
fresh build copied into `D:\AIDP\bin`. The gateway reports the same verdict as the `aidpBinary` block of
`GET /api/diagnostics`. Its `skill_compat` check fails when the installed `aidp` is older than the
`min_aidp_version` declared in this file's frontmatter; the fix is the same. Its `ci_autopilot_hooks`
check is red by design in the gamedev profile.

Agent providers: `~/.aidp/config.json` may hold a `providers` key (default provider, per-provider
`program`/`args`, tier-to-model map). A stage picks its provider by: stage `provider:`, then template
`settings.providers.<role>`, then launch override, then `providers.default`, then `claude`; an unknown
provider is refused by name. `rtk aidp doctor` has a `providers` check (binary present, `--version`) and
`GET /api/diagnostics` lists `providers[]`. See `docs/providers.md`.

**LOC-32:** `aidp-core` exposes four small ports so the rest of the workspace stops calling the system
directly: `clock.rs` (`Clock`/`SystemClock`/`FixedClock`), `id.rs` (`IdGen`/`SystemIdGen`/`FixedIdGen`),
`git.rs` (`Git`/`GitCli`/`RecordingGit`), and `process_runner.rs`
(`ProcessRunner`/`OsProcessRunner`/`ScriptedProcessRunner`). Pricing moved the same way: `cost.rs` reads
`AIDP_MODEL_PRICES` through a `PriceTable` built by `PriceTable::from_env_or_embedded`, replacing the
old process-global `OnceCell` — `AIDP_MODEL_PRICES` itself is unchanged, only how the grid is read.
`aidp-gateway` now depends on `aidp-core`, and its `claude` spawning lives in
`aidp-gateway/src/claude_runner.rs` behind `SessionManager::load_with_runner`. Every `aidp-integrations`
`gh`/`git` spawn resolves its program through `resolve_program`, so a `gh.cmd` shim on `PATHEXT` is
honored by every `rtk aidp gh` verb, on Windows included.
`rtk aidp gh pr-status [<pr>] [--repo owner/name]` reads a PR's merge gate (facts plus verdict); it is read-only and exits 0 whatever the verdict.
`rtk aidp gh pr-comments <pr> [--repo owner/name]` splits a PR's review comments into points: a comment splits at its `##` to `####` headings, else at its top-level list items; a code block is never split. A point id is `<commentId>#<i>`. The `bot` flag is set for an author ending in `[bot]`. The comment carrying the marker `<!-- aidp:pr-comments-summary -->` is excluded.
`rtk aidp gh pr-review-threads --all` also returns `comments[]`, `lastBy`, `addressed` (`direct`, `indirect` or `no`, advisory only), `waitingOnReviewer` and `startLine`.
PR detail: `rtk aidp gh pr-detail|pr-files|pr-file-diff` read a PR; `comment-create|edit|delete`, `review-comment-create|edit|delete`, `review-submit` and `run-rerun --failed` write to it. The daemon keeps drafts and viewed marks in `~/.aidp/gateway/pr-drafts.json` and `pr-viewed.json`. See `docs/gateway-api.md`.

PR attention: the daemon raises deduplicated PR signals (new comment, changes requested, checks red, conflict, mergeable, review requested) at `GET /api/prs/attention`; `POST /api/prs/attention/read` marks them read, and `notifications.pr` in `~/.aidp/config.json` toggles each one. See `docs/gateway-api.md`.
Selected threads only: `rtk aidp gh pr-fix <repo> <n> --threads <ids> [--points <ids>] [--note-file -]` starts a free autonomous session through the daemon (`POST /api/prs/fix`) that fixes those threads, replies and pushes to the PR head branch. Use it for a quick fix of a few threads; use `fix-review-unity` to fix every review comment of a Unity PR.
PR actions: `rtk aidp gh pr-ready`, `pr-update-branch`, `pr-merge`, `thread-reply` and `thread-resolve`; `rtk aidp gh pr-create --draft` opens a draft PR (the `pr_draft` setting sets the default). See `docs/exit-codes.md`.

Test infrastructure notes (LOC-49), relevant when `rtk cargo nextest run --workspace` runs in a `verify` stage:
- `aidp-testkit`'s `ProcShim` installs a real `<name>.exe` on Windows (an argv-recorder dev binary that
  writes one argument per line into `ARGV_FILE`), not a `.bat`: `CreateProcessW` cannot run a `.bat`
  as a command.
