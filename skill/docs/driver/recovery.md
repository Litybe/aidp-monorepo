# Driver: recovery when `aidp` cannot be reached

### Exit 127: `aidp` not found mid-run

Sessions launched by `aidp gateway` receive `AIDP_BIN` (absolute path of the `aidp` binary) and a PATH
prefixed with its directory. The binary can still vanish or the PATH break after launch. If any
`aidp ...` call exits 127 (or the shell says `aidp: command not found`):

1. **Retry the exact same call through `AIDP_BIN`**, keeping `AIDP_SKILL_ROOT` set: bash
   `"$AIDP_BIN" <args>`; PowerShell `& $env:AIDP_BIN <args>`. If it works, use `$AIDP_BIN` for the rest
   of the run.
2. **If `AIDP_BIN` is unset or also fails, STOP and tell the user — never silently.** Report:
   - the run dir (`run_dir` printed by `aidp run init` / `run start`, i.e.
     `<vault>/Pipelines/<repo>/<feature>/<run_id>/`), the `run_id`, and the Workflow `runId` if one exists;
   - the last completed step;
   - the exact command to replay once `aidp` is reachable again:
     `aidp run record-resume --run <run_id> --workflow-run-id <runId> [...]`, with the
     `--pending-gate` / `--approved-gate` / `--crossed-boundary` flag the current branch required,
     then `/pipeline-resume-v7 <run_id>`.

Never abandon a run without saying where it stands.
