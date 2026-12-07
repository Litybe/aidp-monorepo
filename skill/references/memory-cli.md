# Editing aidp memories from the CLI

Use `aidp memory list|show|edit|add` (run from `D:\AIDP` or pass `--project`). Depth only needed when changing or looking up a memory.

## Finding the right scope

- The memory block injected at session start mixes project memories and **global** ones. A global memory (e.g. subagent-model rules) is NOT found by `--project <ProjectKey>` or by the cwd project: `aidp memory show M-N` fails with "not found in project X".
- Address global memories with `--project _global` (`aidp memory show M-N --project _global`, same for `edit`).
- To locate an id of unknown scope: `aidp memory list --q <word>` per project, then try `_global`; or grep the vault's `Knowledge/_global/_memories/` notes for the title.
- `aidp memory list` defaults to active memories of the current project; use `--status stale|archived|superseded|proposed` to widen.

## Editing

- `aidp memory edit M-N --project _global --title "..." --text "..."` replaces title/text wholesale — re-include any part of the old text you want to keep (read it first with `--format json-compact`; pipe through python, since `show` text view truncates long bodies with `...`).
- Hard limits: title ≤ 120 characters, text ≤ 600 characters. The CLI rejects over-limit input and leaves the memory unchanged, so verify with `show` after every edit.
- Quote user words in the text sparingly; state the rule, one clause of why, and the date of the user's instruction.
- Fix a superseded rule in place (edit the memory) rather than adding a second memory; look for overlapping ids (`list --q`, in the project AND `_global`) and propose `aidp memory merge` for duplicates instead of merging unasked.

## Merging duplicates

- `aidp memory merge M-SRC --into M-KEEP --project <P> --no-vault` folds the source (status `superseded`, evidence adds up). Merge only inside one project: a global (`_global`) memory and a project memory cannot be merged, so keep a one-line pointer to the global id in the project one.
- Run `merge` (and `edit`, `sync` when in doubt) with `--no-vault` on any project except `_global` until the vault is known clean; without it the command re-imports the vault notes first (see below).
- Merging two memories whose rule changed: edit the kept one to the final rule BEFORE merging, then check `list --status active` shows the kept id and the source is superseded.

## DB vs vault notes

The database (`D:\AIDP\gateway\memory\memory.db`, table `memories`) is authoritative. The Markdown note in `<vault>/Knowledge/<project>/_memories/...` can lag behind it (different title/text after an edit).

- `aidp memory sync --project _global` is safe: stale notes whose text exceeds 600 characters are rejected on import (DB untouched), and an edited note is rewritten under its new filename. To realign a stale `_global` note, overwrite its body with the DB text, then sync.
- **Never run `sync`/`merge` on a project without `--no-vault` before checking `ls <vault>/Knowledge`.** Project keys that differ only by case (`AIDP` vs `aidp`) share one directory on Windows; its old `_archive` notes are re-imported and archive the whole project (190 memories flipped in one command). Check first with `aidp memory list --project <P> --status archived | wc -l` and compare before/after counts.
- Before any bulk-risk command, snapshot the DB: `python -c "import sqlite3;s=sqlite3.connect('file:D:/AIDP/gateway/memory/memory.db?mode=ro',uri=True);s.backup(sqlite3.connect('D:/AIDP/tmp-fix/memory.db.bak'))"` (D: only, never C:).
- Recovery when memories were archived by mistake: `aidp memory approve` refuses `archived`. Take the pre-incident statuses from an older vault export (e.g. `Knowledge/aidp-monorepo/_memories/**`, frontmatter `status:`), then `update memories set status=? where project=? and num=? and status='archived'` in `memory.db` (sqlite3, WAL, daemon may stay up). Leave memories that were already archived/superseded before the incident. Re-check counts with `aidp memory list --status ...`.
