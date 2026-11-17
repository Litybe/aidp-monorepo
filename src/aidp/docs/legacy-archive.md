# Legacy archive

`aidp vault archive-legacy` is the one manual migration step after the move of ticket, run, flow and
session state to the state database (`<state_dir>/state.db`). The vault ends up holding only knowledge and
the documents the runs produce; the old state files are moved, never deleted.

```
aidp vault archive-legacy [--dry-run | --apply] [--force] [--state-dir <dir>] [--format text|json-pretty]
```

The state directory is `--state-dir`, else `$AIDP_GATEWAY_DIR`, else `~/.aidp/gateway`. It must already hold
`state.db` (start the daemon once, or pass the right directory): the command never creates a database.
**Stop the daemon first.** `--apply` refuses to run when `<state_dir>/daemon.pid` (written by
`start-daemon.ps1`) names a live process; a dry run does not check.

## Steps

1. Every importer whose `meta` marker is missing runs: tickets (`tickets_imported`), runs
   (`runs_imported:<tree>`), flows (`flows_imported:<vault>`), sessions (`sessions_imported`), the dispatcher
   state (`dispatcher_state`, seeded from `dispatcher.json`) and the Pixellab backfill. They never modify a
   legacy file. A dry run runs them too, since the plan depends on their reports.
2. The failures of those imports (stored in `meta`: unreadable ticket notes, run files, flow states, session
   records) and the files that are not in the database after the import (a run, flow or session id the
   database does not know) are listed. A category with any such failure is not archived unless `--force`.
3. `--apply` moves what remains into `<state_dir>/legacy-archive/<UTC yyyymmddThhmmssZ>/`, keeping the path
   relative to the vault root or the state directory, then writes `manifest.json` there (source,
   destination, size, file count per entry; kept files; blocked categories; errors). A rename is tried first;
   across volumes the file is copied, compared byte for byte, then the source is removed (a failed copy is
   dropped and the source stays). Nothing is overwritten. A second run finds nothing and creates no folder.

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
