# Run state

The state of every pipeline run lives in the SQLite state database (`<state_dir>/state.db`, crate
`aidp-state`, migration `0003_runs.sql`). The vault keeps only knowledge and the documents a run produces
(stage reports and outputs, plans, `reply.md`, `workflow.js`, `workflow-result.json`,
`execution-plan.json`, `agent-jobs/*.json`, `pixellab-usage.json`). No run state file, no generated run,
stage, feature, repo or dashboard note is written any more.

## Tables

| Table | Holds |
|---|---|
| `runs` | One row per run, key `run_id`: the `RunState` as JSON without its cold parts (`data`), the daemon view of a native run without its request (`native`, a `NativeRunView` JSON), and the columns queries use: `pipeline_id`, `repo`, `feature` (the ticket key), `mode`, `route_input`, `run_dir`, `workspace_root`, `vault_root`, `status`, `is_final`, `workflow_run_id`, `started_at_ms`, `updated_at_ms`, `ended_at_ms`, `revision`, `cost_usd`, `tokens_billable`, `settled_seen`, `detail_purged`, `pixellab`, `pixellab_balance` |
| `run_cold` | What never changes after the launch, one row per run keyed by `runs.num` (migration `0019_run_cold.sql`): the launch request of a daemon run (`request`, JSON, `null` for a run without a daemon view) and the launch-time parts of the state (`state`, JSON object: `inputs`, `plan`, `knowledge_graph`, `knowledge_snapshot`, `init_warnings`). Written when the run is created and again only when one of these values really changes (the knowledge snapshot is frozen at the first emit, `set_model` rewrites the request). A purged run has no row |
| `run_stages` | One row per stage of a run (`run_id`, `stage`, `position`, status, times, tokens, `model`, `agent_type`, `bucket`, `source`, `input_tokens`, `output_tokens`, `cache_creation_tokens`, `cache_read_tokens`, `cost_usd`) |

A stage whose session ran and then failed (or was cancelled) still adds its tokens and cost to the stage and to the run (`tokens_billable`, `cost_usd`); before, only an accepted reply recorded them, so a failed session showed 0 tokens.

Indexes: by ticket (`feature`, newest first), by repo, by status for the non-final runs (partial index
`is_final = 0`), recent first, by `workflow_run_id`, by `run_dir`, and a partial index for the daemon
runs not yet settled. `status` is the daemon status of a native run (`pending`, `running`, `waiting_gate`,
`paused`, `done`, `failed`, `cancelled`), else the verdict of `run::overall_status`; `is_final` is true for
`done`, `failed` and `cancelled`. `revision` grows by one on every write, from any process. A change to an existing run goes through `run::update`, which re-reads the row, applies a pure closure to the fresh state and writes it back in one IMMEDIATE transaction (the daemon's `RunStore` does the same for the state and the native view), so the daemon and the CLI never overwrite each other. `run::save` replaces a whole row and is only for creating a run, the import and tests.

## Writes and the journal

`runs` is keyed by the integer `num` (migration `0014_run_keys.sql`; `run_id` stays unique and is the foreign key of `run_stages`). Every native status change appends a row to `transitions` (kinds `2` run and `3` stage row, see [native-execution.md](native-execution.md)) in the transaction that stores it.

A write costs few disk pages: `update_native` stores nothing when neither the state nor the view JSON changed (`revision` does not move), and `run_stages` rows are written one by one only when their values changed (a stage that disappeared is deleted). A 12-stage run stepping through begin, settle, a no-op reset and a repeated loop counter went from 48 `runs` updates and 1152 `run_stages` row writes to 25 and 24.

`runs.status` holds two vocabularies of one type, `aidp_core::models::enums::run_status::RunStatus`. A run with a daemon view stores its wire value, `RunStatus::as_str` (`pending`, `running`, `waiting_gate`, `paused`, `done`, `failed`, `cancelled`), written by `RunStore` through `columns_of`. A run without one stores the `RunStatus::skill_word` of `overall_status` (`pending`, `in_progress`, `awaiting_gate`, `paused`, `done`, `failed`), written by `write_run_row` for the CLI and workflow runs; a row with a view keeps the daemon value when the CLI writes it. The journal uses integer codes in both cases.

## Storage

The state database lives on a slow disk, so a run is stored compactly, written as little as possible and its detail dropped once it is old.

### What is cold, summary and purged

- **Cold** (`run_cold`, written once): the launch request and the launch-time parts of the state named above. `core::run::cold` is the one place that cuts a run into hot and cold text (`split`) and joins it back (`join_state`, `join_native`); the gateway's `RunStore` only sees whole views. The skip-unchanged check of `update` and `update_native` compares the hot part and the cold part separately, so a stage change rewrites neither the request nor the inputs. The direct SQL rewriters of paths (`aidp state rebind`, the plain-path migration) rewrite the cold row too.
- **Summary**: the columns of `runs` (`status`, `is_final`, times, `cost_usd`, `tokens_billable`, `feature`, `repo`, `vault_root`, `pipeline_id`, `revision`), the stage rows of `run_stages` and the daemon view. `run::list_summaries`, `run::find_summary`, `run::list_unsettled` and `run::list_ended_since` return a `RunSummary` built from them and never decode `data`. The daemon view of a listing still carries its `request` (the HTTP shape lists it), read from the cold row by the same join.
- **Purged** (`runs.detail_purged = 1`, set by the purge loop through `NativeRunManager::purge_old_details`): the cold row, the journal rows (`transitions` kinds `2` and `3`), from `data` the stage knowledge blocks, plan schedules, assumptions, escalations, guard findings, vault leaks, scope violations, loop counters, gate decisions and, per stage, the summary, follow-ups, skills-not-loaded and verification lists, from `native` the assumptions and escalations, from the launch request everything but the members listed below, and the `agent-jobs/` directory of the run (daemon bookkeeping). Kept: the launch request reduced to `projectId`, `templateId`, `ticket`, `target`, `provider`, `permissionMode`, `headless` and the inputs `route`, `feature`, `jira_key`, `pr_number`, `pr`, `target` (the art gallery, the doctor, the dispatcher and the memory catch-up match on them; a purge also bumps `revision` and `updated_at_ms`), the `signals` of every stage row (a flow reads them as step outputs), every column, the `run_stages` rows, the stage list, the cost and token figures, the stage output paths and every other file of the run directory (reports, outputs, `workflow.js`, `effective-pipeline.yaml`, isolation work).

### Purge rules

The same pass also deletes the `legacy_documents` rows (the original text of every imported legacy flow or run file; nothing reads them after the import) whose `imported_at_ms` is positive and older than the retention period, at most `SESSION_PURGE_BATCH` per batch, oldest first, served by the partial index `legacy_documents_purgeable`; a row with no positive date is never deleted.

A run is purged when it has a daemon view, `is_final = 1`, `status` is `done`, `failed` or `cancelled` (the native vocabulary; the CLI and workflow vocabulary never matches because those rows have no view), it ended more than the retention period ago (`NativeRunManager::purge_old_details` reads `gateway.detail_retention_days` through `retention::detail_cutoff`, the one setting of sessions, flows and runs: default 30, `0` never purges, read at each pass), and it is not purged yet. At most `SESSION_PURGE_BATCH` runs per batch, oldest first, served by the partial index `runs_purgeable` (`ended_at_ms WHERE is_final = 1 AND detail_purged = 0 AND native IS NOT NULL`; a test checks the query plan). The purges (runs, legacy imports, sessions, flows, archived tickets) run in the resident `purge.details` loop (`purge_loop.rs`), never on the start path: it waits `FIRST_DELAY` (60 s) after recovery (`resume_all` of the runs and flows, the queue drain), then repeats each purge in batches of `SESSION_PURGE_BATCH`, `BATCH_PAUSE` (1 s) apart, until a batch comes back short, and starts again every `PASS_PERIOD` (24 h). A batch is one short write transaction that selects and purges together, so a row that turned live since the last batch is never selected. Shutdown stops the loop at the next batch or sleep slice (200 ms). The files a purge deletes are checked first (`purge_paths.rs`): the `agent-jobs` directory only under an absolute run directory, a flow's `reports` directory only under a non-empty repo and key, a session event file only for a plain non-empty id; anything else is logged and skipped. A row without a positive end instant is never selected. A row whose documents are not JSON is marked purged and left as it is. A paused or waiting run is not final and is never purged. Runs driven by the CLI alone (no daemon view) are never purged: `aidp run`, `aidp cost`, `aidp gate`, `aidp knowledge` and the workflow resume read their whole state at any age.

A purged run still lists and shows (`GET /api/runs`, `GET /api/runs/:id`) with `detailPurged: true`, its stages, status and costs, and the reduced `request`. `cancel`, `retry`, `skip` and `approve` on it answer `409` ("the detail of this run was purged after its retention period"). `retry` and `resume_previous_run` only ever touch paused runs, so no live feature needs the detail of a final one. The cold row of a purged run keeps only the reduced request and an empty state, and is never rewritten by a later write. The reduced request holds what the memory catch-up needs (issue and pull request references), so its 30-day window and the retention are independent.

### Readers and writers

`needs`: S summary columns, G stage rows, V daemon view, R launch request (cold), F full `RunState` (cold included). `old final run` says whether the reader can meet a final run past the retention period and what it gets then.

| Reader or writer | Where | Touches | Needs | Old final run |
|---|---|---|---|---|
| `run::save`, `create`, `create_in`, `save_in`, `write_run`, `write_run_at` | `aidp-core/src/run/db.rs` 64-125 | writes `data`, `native`, cold, `run_stages` | F, V, R | creation, import and tests only; never reaches a final run |
| `run::update`, `update_with`, `update_state` | db.rs 135-225 | reads and writes `data` and cold | F | CLI and workflow runs (never purged) from `reconcile.rs`, `gates.rs`, `init.rs`, `stage_knowledge.rs`, `cli/commands/run.rs`; a purged run is not reached |
| `run::update_native`, `update_native_journaled` | db.rs 168-215 | reads and writes `data`, `native`, cold, journal | F, V, R | through `RunStore` only, which refuses a purged run |
| `RunStore::create_in`, `open`, `try_update_journaled` | `aidp-gateway-runs/src/native_runs/state.rs` 168, 227, 291 | whole run | F, V, R | `open` refuses a purged run with `409` |
| `run::find`, `find_by_dir`, `find_by_workflow_run_id`, `load_from`, `load_in` | db.rs 527-575, 765-780 | `data`, cold, `native` | F | CLI `run_loader.rs`, `knowledge.rs`, `runs.rs` 113/158/162 (session to run link: needs ids and paths), `doctor/evidence.rs` 92 (export of the stored state and view): a purged run answers with its slim state, which keeps ids, paths, stage list, cost |
| `run::list` | db.rs 587 | `data`, cold, `native` | F | `issue_cost.rs` 247 (needs stage usage and cost: kept), `cli/commands/status.rs` 59 (stage counts: kept) |
| `run::list_summaries`, `find_summary` | db.rs 592, 536 | columns, `native`, cold request | S, V, R | `native_runs/mod.rs` 602/615 (HTTP list and detail), `recovery.rs` 25 (open runs), `cli/commands/cost.rs` 412, `cli/commands/vault.rs` 75: all work on a purged run |
| `run::list_unsettled`, `list_ended_since` | db.rs 653, 669 | columns, `native`, cold request | S, V, R | `native_runs/mod.rs` 629 (doctor), `memory_ingest.rs` 1048 (catch-up of the last 30 days): a purged run is out of the catch-up period |
| `run::revision`, `revision_by_dir`, `repos`, `workspaces_of_repo`, `count`, `pixellab_missing`, `record_pixellab` | db.rs 573, 685-760 | columns only | S | all work on a purged run |
| `RunCosts` | `aidp-gateway-sessions/src/run_costs.rs` 14-27 (feeds `ticket_cost.rs`, `ticket_ceiling.rs`, `usage.rs`) | columns and `run_stages` | S, G | cost reports of old runs keep working |
| `art_assets.rs` `ticket_of`, `is_art` | `aidp-gateway/src/art_assets.rs` 130-151 | view `request` | V, R | ticket, target, inputs `route`, `feature`, `jira_key` are kept: a purged art run stays in the gallery |
| `doctor/mod.rs` report texts | `aidp-gateway/src/doctor/mod.rs` 828-831 | view `request` | V, R | `ticket`, `target` kept |
| `doctor/mod.rs` follow-up request | doctor/mod.rs 945-952 | view `request` | V, R | `provider`, `permissionMode`, `headless` kept |
| `doctor/detect.rs` paused and replaced runs | `aidp-gateway/src/doctor/detect.rs` 401-428 | view `request` | V, R | `ticket`, `target`, `projectId` kept |
| `dispatcher.rs` live ticket run check | `aidp-gateway/src/dispatcher.rs` 2378 | view `request` | V, R | live runs only; `ticket` kept anyway |
| `flows/step_outputs.rs` `native_outputs` | `aidp-gateway-flows/src/flows/step_outputs.rs` 62 | stage rows `signals` | V | `signals` kept: a step ended long ago re-reads its outputs |
| `run::purge_details` | `aidp-core/src/run/purge.rs` | `data`, `native`, cold, journal, `detail_purged` | F, V | the purge itself |
| `state rebind` | `aidp-gateway/src/state_rebind.rs` 168, 218 | rewrites `data`, `native`, cold | F, V, R | rewrites purged rows as well (their JSON is shorter) |
| plain-path migration | `aidp-state/src/plain_migration.rs` 137, 192 | rewrites `data`, `native`, cold | F, V, R | same |
| legacy import | `aidp-core/src/run/import.rs` 177 | writes through `write_run_at` | F, V | imports legacy files; never touches a purged row |
| legacy archive, `aidp vault archive-legacy` | `aidp-gateway/src/legacy_archive/` | files only | none | n/a |
| `aidp run ...` CLI | `aidp-cli/src/commands/` | through `load_in` and `update_state` | F | CLI runs are never purged; a purged daemon run loads its slim state |
| flows `resume_previous_run` | `aidp-gateway-flows/src/flows/executor.rs` 982 | `resume_paused` of the run manager | V | paused runs only |

From this table: a listing needs only the summary columns plus the view; the heavy parts a final run does not need once it is old are exactly the cold row, the journal and the detail keys listed above; `failed` is purgeable because the daemon retries only a paused run.

### Measured

A native run of 6 stages carrying an 8 KB request and 2 KB of inputs, each stage change stored in `runs` (`data` plus `native`): 6 writes of 67,998 bytes in all before the cold row, 6 writes of 7,110 bytes in all after (the request and the inputs are no longer rewritten). The number of row writes is unchanged (the 12-stage test still counts 25 `runs` and 24 `run_stages` writes). A listing no longer reads `data`: a test corrupts every `data` column and the HTTP list, detail and unsettled listings still answer.

### Visible behaviour

- `GET /api/runs` and `GET /api/runs/:id` are unchanged for a run that is not purged; a purged run adds `detailPurged: true` and the reduced `request`.
- A run whose `data` cannot be parsed used to vanish from every listing; the summary listings now show it.
- `cancel`, `retry`, `skip` and `approve` on a purged run answer `409` instead of `404` or `already ended`.
- `aidp cost anomaly` and `aidp vault status` read columns, not the state document.

## Reading and writing

`aidp_core::run::save` writes the run row and its stage rows in one transaction; `run::load_in` reads by
primary key. `run::save` generates no note. Agents never read a state file: they run
`aidp run show <run_id> --json` (full state) or `aidp run summary --run <run_id>` (short form).
`aidp status`, `aidp cost`, `aidp gate`, `aidp run ...` and `aidp knowledge` go through the same tables.

## Which database a run uses

`run::database_for(vault_root, workspace_root)` resolves the database bound to the vault
(`aidp_state::resolve_for_vault`); the daemon binds its vault to `<state_dir>/state.db`. A run with no
vault (the legacy `<workspace>/.aidp/pipelines/<run_id>` layout) resolves through its workspace root, which
no daemon binding covers, so it uses the default state database of the process: `$AIDP_GATEWAY_DIR`, else
`~/.aidp/gateway/state.db`. The CLI and the daemon therefore agree as long as they share that
directory. `aidp gateway serve --state-dir X` warns at start, naming `AIDP_GATEWAY_DIR`, when X is not the
directory a CLI process resolves; the daemon refuses to start when `X/state.db` cannot be opened (sessions
are never kept in memory only). Test binaries and processes with `AIDP_FORBID_DEFAULT_STATE` set refuse the default database;
tests bind their workspace with `aidp_state::IsolatedState` (`TempWorkspace` does it).

## One-time import

The first time a database serves a vault (or a legacy workspace), `run::import_tree` reads every
`run-state.json` and `native-run.json` below `<vault>/Pipelines` (and `<workspace>/.aidp/pipelines`),
skipping dot directories such as `.worktree`. Unreadable or partial files are counted in the import report
(`meta` key `runs_import_report:<tree>`); old files are never modified or deleted. The marker is the `meta`
key `runs_imported:<tree>`. `native-runs/index.json` and `memory/vault-index.sqlite` are not imported: both
only indexed what the importer already finds.

## Pixellab usage

`pixellab-usage.json` is written by the art stages inside their stage directory. The daemon (when a native
stage settles or ends) and `aidp run reconcile` read it once and record the totals and the newest balance on
the run row (`runs.pixellab`, `runs.pixellab_balance`); the usage and Pixellab routes read those columns and
nothing scans for the file.

Runs imported before the usage was recorded get it from a one-time step at daemon start (`meta` row
`pixellab_backfilled`): it reads each run's `pixellab-usage.json` files once.

## Knowledge notes

The only generated notes left are the navigation notes of `Knowledge/` (`_Knowledge.md`, `_<repo>.md`,
`Features/_Features.md`). They are written when a run ends (`reconcile` on a finished Workflow run, a native
run reaching a final status) and by `aidp knowledge index`; they read the `Knowledge/` tree only.

## Flows, sessions and the dispatcher

The same database holds the flow runs (`flows`, `flow_journal`), the sessions (`sessions`) and the
dispatcher state (the `dispatcher_state` row of `meta`). The daemon loads only the queued and running
sessions into memory; past sessions are read with SQL (status, project, ticket, time range, text,
limit). A session's event log, `sessions/<id>.events.jsonl`, stays an append-only file read on demand. A live session keeps one buffered append handle on it (`EventLog`) instead of opening the file per event: the buffer is written at a turn end, a question or an error, every 64 events, when an append finds the last write 2 s old, before any read of the file, when the session is released and at daemon shutdown. A crash loses at most the events buffered since the last write (under 64, and the events of the last 2 s of an active turn); a torn last line is skipped by both readers.
The legacy `flows/`, `sessions/<id>.json` and `dispatcher.json` files are imported once and never
modified or deleted. The three 60 s loops (dispatcher, flow recovery, doctor) do indexed reads only
and write nothing while the system is idle; `StateDb::io_counts` lets a test prove it.

## Archiving the legacy files

Once imported, the old state files only take space and confuse readers of the vault. The one manual step
`aidp vault archive-legacy` moves them into `<state_dir>/legacy-archive/<UTC timestamp>/` (dry run by
default, daemon stopped for `--apply`): see [legacy-archive.md](legacy-archive.md).

## Compacting the database

`aidp state vacuum [--state-dir DIR] [--force]` runs `VACUUM`, `ANALYZE` and `PRAGMA optimize` on the state database and prints `{bytes_before, bytes_after}`. It takes the daemon lock like `aidp state rebind`, so it refuses while a daemon holds the directory. Every link between a session, flow, run or ticket and its cold, journal or stage rows uses the stable integer key of its table, so the rebuild keeps them. Old final daemon runs lose their detail at daemon start (see "Storage"), so the file shrinks as runs age.
