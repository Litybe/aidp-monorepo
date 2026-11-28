# Run state

The state of every pipeline run lives in the SQLite state database (`<state_dir>/state.db`, crate
`aidp-state`, migration `0003_runs.sql`). The vault keeps only knowledge and the documents a run produces
(stage reports and outputs, plans, `reply.md`, `workflow.js`, `workflow-result.json`,
`execution-plan.json`, `agent-jobs/*.json`, `pixellab-usage.json`). No run state file, no generated run,
stage, feature, repo or dashboard note is written any more.

## Tables

| Table | Holds |
|---|---|
| `runs` | One row per run, key `run_id`: the full `RunState` as JSON (`data`), the daemon's view of a native run (`native`, a `NativeRunView` JSON) and the columns queries use: `pipeline_id`, `repo`, `feature` (the ticket key), `mode`, `route_input`, `run_dir`, `workspace_root`, `vault_root`, `status`, `is_final`, `workflow_run_id`, `started_at_ms`, `updated_at_ms`, `ended_at_ms`, `revision`, `cost_usd`, `tokens_billable`, `settled_seen`, `pixellab`, `pixellab_balance` |
| `run_stages` | One row per stage of a run (`run_id`, `stage`, `position`, status, times, tokens, `model`, `agent_type`, `bucket`, `source`, `input_tokens`, `output_tokens`, `cache_creation_tokens`, `cache_read_tokens`, `cost_usd`) |

Indexes: by ticket (`feature`, newest first), by repo, by status for the non-final runs (partial index
`is_final = 0`), recent first, by `workflow_run_id`, by `run_dir`, and a partial index for the daemon
runs not yet settled. `status` is the daemon status of a native run (`pending`, `running`, `waiting_gate`,
`paused`, `done`, `failed`, `cancelled`), else the verdict of `run::overall_status`; `is_final` is true for
`done`, `failed` and `cancelled`. `revision` grows by one on every write, from any process. A change to an existing run goes through `run::update`, which re-reads the row, applies a pure closure to the fresh state and writes it back in one IMMEDIATE transaction (the daemon's `RunStore` does the same for the state and the native view), so the daemon and the CLI never overwrite each other. `run::save` replaces a whole row and is only for creating a run, the import and tests.

## Writes and the journal

`runs` is keyed by the integer `num` (migration `0014_run_keys.sql`; `run_id` stays unique and is the foreign key of `run_stages`). Every native status change appends a row to `transitions` (kinds `2` run and `3` stage row, see [native-execution.md](native-execution.md)) in the transaction that stores it.

A write costs few disk pages: `update_native` stores nothing when neither the state nor the view JSON changed (`revision` does not move), and `run_stages` rows are written one by one only when their values changed (a stage that disappeared is deleted). A 12-stage run stepping through begin, settle, a no-op reset and a repeated loop counter went from 48 `runs` updates and 1152 `run_stages` row writes to 25 and 24.

`runs.status` holds two vocabularies. A run with a daemon view stores the `NativeRunStatus` wire value (`pending`, `running`, `waiting_gate`, `paused`, `done`, `failed`, `cancelled`), written by `RunStore` through `columns_of`. A run without one stores `overall_status` of the state (`pending`, `in_progress`, `awaiting_gate`, `paused`, `done`, `failed`), written by `write_run_row` for the CLI and workflow runs; a row with a view keeps the daemon value when the CLI writes it. The journal uses integer codes in both cases.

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
limit). A session's event log, `sessions/<id>.events.jsonl`, stays an append-only file read on demand.
The legacy `flows/`, `sessions/<id>.json` and `dispatcher.json` files are imported once and never
modified or deleted. The three 60 s loops (dispatcher, flow recovery, doctor) do indexed reads only
and write nothing while the system is idle; `StateDb::io_counts` lets a test prove it.

## Archiving the legacy files

Once imported, the old state files only take space and confuse readers of the vault. The one manual step
`aidp vault archive-legacy` moves them into `<state_dir>/legacy-archive/<UTC timestamp>/` (dry run by
default, daemon stopped for `--apply`): see [legacy-archive.md](legacy-archive.md).

## Compacting the database

`aidp state vacuum [--state-dir DIR] [--force]` runs `VACUUM`, `ANALYZE` and `PRAGMA optimize` on the state database and prints `{bytes_before, bytes_after}`. It takes the daemon lock like `aidp state rebind`, so it refuses while a daemon holds the directory. Every link between a session, flow, run or ticket and its cold, journal or stage rows uses the stable integer key of its table, so the rebuild keeps them. Run rows are not purged: a final run keeps its `data` and `native` documents, which every run listing parses.
