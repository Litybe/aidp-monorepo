# Handling Pipeline Stages in Restricted Container Environments

Some execution environments (Windows App containers, certain CI runners, restricted shells) cannot fork/exec native Git or GH binaries — `rtk git` and `rtk gh` fail with "Access is denied" (os error 5).

## Detect
- `rtk git status --porcelain` → exit 1 with "fork/exec ... git.exe: Access is denied"
- `rtk gh repo view ...` → same error
- Python `subprocess.run(["git", "--version"])` also fails

## Workaround for Prepare Stage (unity-test pipeline)

When Git/GH are unavailable but the working directory is a valid Unity project checkout:

1. **Read `.git` file** to find the worktree path and HEAD ref:
   ```
   cat .git                    # gitdir: /path/to/main/.git/worktrees/<name>
   cat /path/to/main/.git/worktrees/<name>/HEAD  # ref: refs/heads/<branch>
   ```

2. **Infer repo** from project name (folder) or AGENTS.md / CLAUDE.md context

3. **Infer PR** from branch name (`feat/GH-<issue>`) if no PR input given

4. **Assume test_round = 1** (first run) since PR comments cannot be fetched

5. **Read criteria from existing scenario files** `Assets/Tests/Playtest/Scenarios/issue-<n>-ca<k>.json` — they encode the CA text and SFX IDs

6. **Scan probes/commands** via filesystem: `Assets/Scripts/Playtest/*Probe.cs`, `*Command.cs`

7. **Record all inferences in `assumptions[]`** in the reply envelope with `choice`, `reason`, `rejected_alternative`

## Template Instruction Gap

The `unity-test.yaml` prepare stage instructions assume `rtk gh repo view` and `rtk git status` work. In restricted environments, the executor must:
- Skip the blocked calls
- Use filesystem reads instead
- Document every inference as an assumption
- Set `pr: null` and `test_round: 1` when unverifiable

## Applies to
- `prepare` stage of `unity-test` pipeline
- Any stage that reads git/GH state in a container without native fork permission

## Not a fix for
- Missing Git installation (install Git)
- Network/auth issues with GH (configure token)
- Real permission errors on the repo filesystem (fix ACLs)

This is specifically for **Windows App container / MSYS fork-exec denial** where the binaries exist on PATH but `CreateProcess` fails with ERROR_ACCESS_DENIED (5).