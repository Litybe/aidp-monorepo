# Benchmark KPIs — v3 vs v4 vs v7

> v7 (Workflow-native engine) runs the **same scenarios** as v4 via
> `/run-pipeline-v7 <template> <target>`. Invoke with
> `aidp bench run --versions v4,v7 --scenarios all`. The report prints both
> `v3 → v4` and `v4 → v7` deltas.

## Primary

| KPI | Source | Aggregation | Cible v4 vs v3 |
|---|---|---|---|
| Tokens totaux (in+out) | transcript JSON `usage` | median | −40 % |
| Tokens orchestrateur | transcript filtered by main thread | median | −50 % |
| Wall-clock (s) | run-state `started_at`/`finished_at` | median | −20 % |
| Round-trips LLM | count of API calls | median | −25 % |
| AskUserQuestion count | events log | median | constant ou ↓ |
| Quality score (1–5, 4 axes) | blind LLM judge (skill `aidp-bench-judge`) | mean | ≥ v3 (≥ 4.0) |
| Scope violations | `aidp scope check` blocked count | sum | 0 |
| Failure rate | scenarios non terminés | ratio | ≤ v3 |
| Coût $ | tokens × prix modèle | sum | −40 % |

## v7-specific robustness KPIs (expected by construction)

v7's value is robustness the v4 transcript barely exercised. Targets vs v4:

| KPI | Source | Expectation for v7 |
|---|---|---|
| Driver-protocol violations | main transcript: missing `--last-tokens`, mis-parsed reply, skipped step | **0** — the JS Workflow loop is deterministic, not LLM-driven |
| Reply-parse failures | `aidp reply parse` errors | **0** — replies are schema-validated (`agent({schema})`), no free-text parsing |
| Scope escapes | `aidp scope check` blocked count + worktree isolation | ≤ v4 (executor stages may run in worktrees) |
| Wall-clock on parallel templates (audit) | duration median | ↓ vs v4 — independent dimensions run via `parallel()` |
| Gate accuracy | gate stages paused == gates expected from inputs | 100% (gates evaluated at compile time / `awaiting_gate`) |
| Reproducibility (CV) | coefficient of variation across repeats | ≤ v4 — deterministic control flow |

> Status: the first two are **structural** (cannot occur in v7 by design); the
> rest are measured. Determinism (CV) and gate-accuracy instrumentation in
> `aidp-bench` are a documented follow-up — today they are asserted from the
> emitted script's structure and the run-state.

## Stat tests

- **Mann-Whitney U** sur tokens et wall-clock entre v3 et v4 (n = 3 répétitions × 12 scénarios = 36 par version).
- p < 0.05 pour considérer le gain significatif.
- Stddev reportée par scénario.

## Modèles figés

- Orchestrateur : Opus 4.7 (`claude-opus-4-7`)
- Sub-agents : Sonnet 4.6 (`claude-sonnet-4-6`)
- Judge externe : Opus 4.7, session indépendante, blind sur la version.

## Sortie

- `benchmark/results/<date>/raw.json` (1 ligne par run)
- `benchmark/results/<date>/aggregated.json`
- `benchmark/results/<date>/report.md`
