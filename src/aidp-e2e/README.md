# aidp-e2e

End-to-end tests of `aidp`: the **installed binary** against the **real skill**, with no mock,
no fixture template and nothing compiled from the aidp sources.

| Repository | Holds |
|---|---|
| `AlexisVuk/ai-dev-pipeline-v7` | The `aidp` Rust workspace, with its unit and integration tests (every external input mocked, templates frozen under `fixtures/skill`). |
| `AlexisVuk/ai-dev-pipeline-skill` | The Claude skill: `SKILL.md`, `templates/`, `agents/`, `commands/`, `hooks/`. |
| `AlexisVuk/aidp-e2e` (this one) | The tests that need both, for real. |

## What is covered

| Test file | Checks |
|---|---|
| `tests/templates.rs` | The skill ships the expected templates; `aidp validate --all` accepts them all; every template goes through `run init` and `workflow emit`, and the emitted script parses with `node --check` when `node` is installed. |
| `tests/skill.rs` | Every flow definition validates; `aidp doctor` finds the skill, its templates and agents, and the binary meets the skill's `min_aidp_version`; no template declares an off-topic skill; `dev-aidp` holds the aidp clippy gate and its own cargo target directory. |
| `tests/live.rs` | **Opt-in.** A real `dev-exemple` run (`aidp run exec --foreground`) on a fresh copy of `benchmark/fixtures/sample-service`, with real agent sessions and a scratch vault. Skipped unless `AIDP_E2E_LIVE=1`: it costs tokens and minutes. Known failure: in `--foreground` no one answers the permission prompts of the stage sessions, so their writes into the vault are denied and the run pauses at the first stage. |

`benchmark/` holds the benchmark scenarios, the sample service and the `emit-ab` scripts, run
with `aidp bench` from this directory. `emit-ab` needs `AIDP_SKILL_ROOT` set to the skill checkout
under test, and uses `AIDP_BIN` or the `aidp` on `PATH`.

## Running

```bash
AIDP_BIN=~/.aidp/bin/aidp AIDP_SKILL_ROOT=~/.claude/skills/ai-dev-pipeline-v7 cargo test
```

| Variable | Default | Meaning |
|---|---|---|
| `AIDP_BIN` | `aidp` on `PATH` | The binary under test. |
| `AIDP_SKILL_ROOT` | `~/.claude/skills/ai-dev-pipeline-v7` | The skill under test. |
| `AIDP_E2E_LIVE` | unset | `1` runs `tests/live.rs`. |

Every test runs in a scratch home and vault, with no reachable daemon: the real vault and the
running gateway are never touched.

## CI

`.github/workflows/e2e.yml` installs the `aidp` release asked for (the latest by default),
checks out the skill at `master` (or the ref asked for), and runs the suite. It runs on every
push and pull request here, by hand (`workflow_dispatch`), and when either other repository asks
for it (`repository_dispatch`, type `aidp-e2e`). Reading the two private repositories needs the
`AIDP_REPOS_TOKEN` secret (read access to both).
