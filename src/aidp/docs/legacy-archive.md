# Legacy archive

`aidp vault archive-legacy` is the one manual migration step after the move of ticket, run, flow and
session state to the state database (`<state_dir>/state.db`). The vault ends up holding only knowledge and
the documents the runs produce; the old state files are moved, never deleted.

```
aidp vault archive-legacy [--dry-run | --apply] [--force] [--state-dir <dir>] [--format text|json-pretty]
```

The state directory is `--state-dir`, else `$AIDP_GATEWAY_DIR`, else `~/.aidp/gateway`. It must already hold
`state.db` (start the daemon once, or pass the right directory): the command never creates a database.
**Stop the daemon first.** A daemon takes an exclusive advisory lock on `<state_dir>/daemon.lock` when it starts
and holds it until the process ends; a second daemon on the same state directory refuses to start. `--apply` (and
`aidp state rebind`) try to take the same lock and refuse when they cannot, or when the lock file cannot be opened
at all: the check fails closed. A lock file with no holder, left by a stopped daemon, blocks nothing. A dry run does
not check. The lock is taken before the daemon binds its port or logs that it listens.

On a filesystem that cannot lock files at all (an error other than "would block", such as `ENOLCK` or
"unsupported"), the daemon still starts but logs a loud warning that single-instance protection is unavailable.
`--apply`, `aidp state rebind` and `aidp state import --retry` cannot tell whether a daemon runs there, so they
refuse unless `--force` is given: stop every daemon on that state directory yourself first.

## Imports that keep failing

A one-time importer (tickets, runs, flows, sessions) skips a file it cannot read or write, counts it in its report
and commits the rest. An importer that itself fails the same way three starts in a row is given up: it is no
longer attempted at start, `aidp doctor` names it and `archive-legacy` lists it as a blocker.
`aidp state import` lists the given-up imports; `aidp state import --retry` (daemon stopped) forgets them and
imports again. The reports of an import that was interrupted and resumed add up every pass.

## Blockers

A **blocker** is a legacy file the archive cannot prove is safe to move because the database does not hold
everything it holds, or because the import of its category failed. Blockers are listed under `blocked` in the
report (category, path, reason, identical in a dry run and with `--apply`). A category with at least one
blocker is not archived unless `--force`; with `--force` it is archived as is and the database is left
untouched. The blockers are:

- a failure recorded by an importer: an unreadable ticket note, run file, flow state or session record, an
  importer given up after repeated failures, and an unparsed journal line (`bad_events`);
- a stored ticket import report that cannot be read, since what the ticket import skipped is then unknown;
- a run, flow or session id that is in a file but not in the database after the import;
- a ticket note that differs from the database: edited since the import, recorded by no import while the
  database already has its key, or sharing its key with another note;
- a ticket note not in the database yet (a dry run only: `--apply` imports it first);
- a ticket note with no parseable frontmatter, which no importer can read.

## Steps

1. Every importer whose `meta` marker is missing runs: tickets (`tickets_imported`), runs
   (`runs_imported:<tree>`), flows (`flows_imported:<vault>`), sessions (`sessions_imported`), the dispatcher
   state (`dispatcher_state`, seeded from `dispatcher.json`) and the Pixellab backfill. They never modify a
   legacy file. A dry run runs them too, since the plan depends on their reports.
2. The failures of those imports (stored in `meta`: unreadable ticket notes, run files, flow states, session
   records) and the files that are not in the database after the import (a run, flow or session id the
   database does not know) are blockers.
   For the tickets, every `<service>/*.md` and `<service>/archive/*.md` note is also compared with the
   database. A note never updates a database ticket: the only automatic action is `--apply` inserting a
   note whose key is absent. For a key the database holds, the note is fine only when it is byte-identical
   to the note recorded at import (`ticket_imported_notes`, recorded by path only for the note whose row
   the import inserted). Anything else (edited note, no recorded import, the same key in another note, a
   note with no parseable frontmatter) is a blocker of the `todo` category, as are unparsed journal lines
   (`bad_events`); with `--force` the note is archived as is and the database ticket is left untouched. Files no importer reads
   (attachments, boards, unknown state files) move with the folder and are listed in `listed`.
3. `--apply` moves what remains into `<state_dir>/legacy-archive/<UTC yyyymmddThhmmssZ>/`, keeping the path
   relative to the vault root or the state directory, then writes `manifest.json` there (source,
   destination, size, file count per entry; kept files; blockers; errors). A folder is renamed whole
   when the volume allows it; otherwise it moves file by file: rename, else copy, compare byte for byte, then
   remove that one source file. A verified copy is never deleted and no source tree is removed recursively;
   source folders go only once empty. On the first error the move stops, everything already copied stays,
   and the manifest (rewritten after every entry) lists per entry the `moved` and `remaining` files. A rerun
   resumes in the same folder (the one whose `complete: false` manifest has the latest `created_at`; the manifest it replaces is kept
   as `manifest-previous-<n>.json`, and the new `manifest.json` also lists every entry the earlier applies moved). A symbolic
   link or junction in the tree is recreated in the archive and the link itself removed, never what it points to), so retries do not pile up copies. A read-only attribute on a source file is cleared
   once its copy is verified, and empty source folders are removed without following a link or junction. Nothing is overwritten. A second run with nothing left
   finds nothing and creates no folder.

## Exit code

A dry run exits 0 whatever it finds. `--apply` prints the full report, then exits:

| Code | When |
|---|---|
| 0 | every category was archived (or nothing was left to archive) |
| 4 | at least one blocker (`blocked` in the report) kept its category from being archived; with `--force` those categories are archived as is, the report still lists the blockers and the exit code is 0 |
| 1 | an error occurred while moving (`errors` in the report); it takes precedence over 4 |

A script can therefore tell a finished migration (0) from one that moved nothing or only part of the state.

## What moves

| Category | Moved |
|---|---|
| `todo` | `<vault>/TODO/` as a whole, `.state/` included (its `config.yaml` and `routing.yaml` were copied to the state directory by the import) |
| `runs` | `run-state.json` and `native-run.json` of a run folder of `<vault>/Pipelines` (same rule as the importer: at most four levels deep, dot folders skipped) whose run is in the database |
| `flows` | `state.json`, `runtime.json`, `journal.jsonl` directly in `Pipelines/<repo>/<KEY>/flow/`, when `state.json` is a flow state present in the database. `flow/reports/` and `flow/inputs/` stay |
| `generated-notes` | the notes the old generators wrote, see below |
| `sessions` | `<state_dir>/sessions/<id>.json` of a session in the database. `*.events.jsonl` stay |
| `indexes` | `flows/index.json`, `native-runs/index.json`, `memory/vault-index.sqlite*` of the state directory |
| `dispatcher` | `<state_dir>/dispatcher.json` |

Stage output documents named `state.json` (templates `dev-unity`, `fix-review-unity`) live in stage folders
and are never moved: only a `state.json` directly under `<ticket>/flow/` is looked at, and it is moved
only if it parses as a flow state (`def` field) known to the database; any other JSON there is left and listed.

## Recognising generated notes

A file is a generated note only if all of this holds, else it stays (and is listed when its name fits a
generator slot):

- name and place: `Pipelines/_Pipelines.md`; `_flow.md` in a ticket folder; `_<folder name>.md` in a repo
  folder (kind `repo`), a ticket folder (`feature`) or a deeper folder (`run`, `stage`);
- it starts with a `---` frontmatter containing the line `aidp: <kind>` with `<kind>` one of `dashboard`,
  `repo`, `feature`, `run`, `stage`, `flow` consistent with the place (`knowledge*` notes are generated
  and kept: they are not state);
- every kind but `flow` ends with the footer line ``*Note générée par `aidp` — toute édition manuelle sera
  écrasée au prochain run.*`` (a note edited by hand no longer ends with it and stays); the `flow` note
  carries `tags: [aidp/flow]` and a `# Flow ` heading;
- it is at most 1 MiB.

Nothing in `Knowledge/` is ever touched.

## Moving the vault

`aidp state rebind --vault <new path>` re-points the database at a vault folder that moved or was renamed
(stop the daemon first). It sets `meta.vault_root`, renames the `runs_imported:`, `runs_import_report:`,
`flows_imported:` and `flows_import_report:` markers to the new path, and rewrites the `run_dir`,
`workspace_root` and `vault_root` columns and the paths inside the stored run state and daemon view.
Tickets, flows and sessions hold no absolute path. A database refuses a vault other than the recorded one and
names this command. A vault path that is not an existing directory records nothing, so a wrong
`AIDP_VAULT` never locks the database.

Every stored path is in its plain spelling: on Windows a canonical `\\?\C:\x` is stored as `C:\x` and
`\\?\UNC\srv\share\x` as `\\srv\share\x`. Paths are compared ignoring that prefix, a trailing separator and,
for drive and network paths, case and separator kind, so the vault named in any spelling is the recorded one.
A database written by an earlier build is rewritten once when it opens (`meta.plain_paths_migrated`).

`aidp ticket import [--retry]` lists, and with `--retry` imports, the legacy notes that failed to import
before or appeared since; `aidp doctor` counts the failed ones.
