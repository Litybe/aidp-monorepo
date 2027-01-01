# Driver: reading reconcile output

Moved from `SKILL.md` step 6.

   If the pricing grid named by `AIDP_MODEL_PRICES` is missing, unreadable, or not valid JSON, reconcile
   still succeeds (exit 0, summary printed): every stage's usage reads `source: "unavailable"` with no
   `cost_usd` key, the run carries no top-level `cost` key at all, and one stderr line names
   `AIDP_MODEL_PRICES` and the file. Relay that line; it is not a failure.
   If `aidp run reconcile` prints a `warning:` line about a plan stage's task count — a `0/N` sitting
   under a stage that itself succeeded — **relay it and do not read the count as failed work**. It means
   the per-task outcomes never reached run-state, which is a reporting failure, not a run failure. The
   likeliest cause is handing `reconcile` a *wrapped* result: it wants the workflow object itself (the
   `.result` of what a background `Workflow` returns), not the enclosing envelope. Re-run `reconcile`
   with the unwrapped object; never re-run finished work on the strength of that count alone.

   `aidp run reconcile` also derives a scope verdict from git, and this **never affects its exit
   code** — reconcile always exits 0 (gated by `settings.verify_scope`, default `true`). If the
   reconciled summary carries a non-empty `scope_violations` (paths a successful stage wrote outside
   its declared `scope`, folded into the run state), relay that to the user as information — it is
   not a pause and not a failure. `aidp scope verify --run <run_id>` is the command that exits non-zero
   on a violation. A `warning: scope not verifiable: …` (or `vault leaks not verifiable: …`) line means git
   failed: relay it, an empty `scope_violations` then proves nothing. `aidp run verify --run <run_id>` replays the separate output-content checks
   (`StageState.verification`); `aidp git outcomes` reports whether a stage's commits were later
   reverted or hotfixed.

   Every one of the five result shapes above — `done`, `awaiting_gate`, `awaiting_plan`,
   `awaiting_composite`, `paused` — can also carry `guard_findings`: prompt-injection patterns the
   emitted script's own guard caught at a
   stage-to-stage recollement (`fanin`, `taskin`, `taskUp`, `up`). A non-empty `guard_findings` is
   **neither a pause nor an error** — the suspect block was wrapped and labeled untrusted, never
   stripped, and the branch you are already on still applies exactly as documented above.
   `aidp run reconcile` folds it into the run state under the same key; relay it to the user as
   information, the same way as `scope_violations`.

   A review stage's `has_blocking_findings` is no longer a model's word alone: the synthesis stage of
   `templates/legacy/review.yaml` calls `aidp findings merge --input <p> --input <p> ... --out <p>` **itself**,
   which recomputes `severity_counts` and derives `has_blocking_findings` from the merged findings
   instead of trusting a summary. You never call `aidp findings merge` yourself — it is the stage's own
   work, same as any other `aidp` subcommand a sub-agent runs.

   A stage can also report an item as `cancelled` — a fan-out shard or a plan task denied dispatch for
   lack of budget, distinct from one that actually failed — without the run itself failing:
   `cancelled` is a per-item status inside `fanin`/`taskin`, not a run status. `settings.on_item_failure`
   (default `pause`) decides whether a failed or cancelled item still stops the stage, or is instead
   named to the merge sub-agent so the stage can carry on.
