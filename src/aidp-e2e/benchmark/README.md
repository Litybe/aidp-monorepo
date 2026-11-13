# Benchmark harness — v3 vs v4

## Goal

Prove (or refute) the v4 KPI targets in `kpis.md` versus v3, on the same scenarios, in the same environment.

## Layout

```
benchmark/
├── kpis.md            # KPI definitions and stat tests
├── scenarios/         # 12 .yaml scenarios, one per task
├── fixtures/
│   └── sample-service/   # small .NET + Lambda TS test repo (TODO)
└── results/<date>/    # produced by `aidp bench run` + `aidp bench report`
```

## Mock infrastructure

| System | How |
|---|---|
| Jira + Confluence | `mockserver` Docker container, expectations seeded from `fixtures/mock-atlassian/expectations/*.json` |
| GitHub | `gitea` Docker container, repo pre-cloned of `fixtures/sample-service/`, `gh` configured against `gitea_host` |
| Teams | local webhook capture (single `python -m http.server` echoing payloads to a file) |

A single `docker compose up` brings them all up. Compose file lives at `fixtures/docker-compose.yml` (TODO).

## Running

From the root of this repository, with `aidp-bench` built in the aidp repository
(`cargo build --release -p aidp-bench` there):

```bash
"$AIDP_SRC/target/release/aidp-bench" run --versions v3,v4 --scenarios all --repeats 3
```

The runner:
1. For each (scenario, version, repeat):
   - Spins an isolated git worktree of `fixtures/sample-service/`.
   - Invokes Claude Code non-interactively with the appropriate template (e.g. `claude -p "/run-pipeline-v3 ..."` vs `/run-pipeline ...`).
   - Captures the transcript, including token usage from each API call.
   - Saves produced artifacts to `results/<date>/<scenario>-<version>-<i>/`.
2. After all runs:
   - Spawns an Opus session loaded with `aidp-bench-judge` skill, blind-judges each pair, writes `judge.json`.
   - Aggregates KPIs, runs Mann-Whitney U on tokens & wall-clock.
3. Emits `report.md` with a table per KPI, per scenario, with stddev.

## Why mocks (not real systems)

- Determinism — variance from real Jira latency, GitHub queue, Confluence rate-limiting would dominate the signal.
- Cost — running 36 v3 + 36 v4 scenarios against real Atlassian Cloud is wasteful and risks polluting the team's project.
- Reproducibility — anyone can re-run `docker compose up && aidp-bench run`.

## Status

- KPI definitions: ✅ (`kpis.md`)
- Scenario list: ✅ (12 entries in `scenarios/README.md`)
- Scenario 01 fleshed: ✅
- Fixtures: 🟡 (TODO — port a small .NET + TS sample, or symlink an existing internal one)
- Mock compose: 🟡 (TODO)
- Runner: 🟡 (scaffold in `crates/aidp-bench/` of the aidp repository)
- Judge: ✅ (skill `aidp-bench-judge`)
