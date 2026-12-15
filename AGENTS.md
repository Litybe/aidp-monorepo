# AGENTS.md — AIDP monorepo

Monorepo-level rules only. Each sub-project has its own AGENTS.md, loaded when you work there:
`src/aidp/AGENTS.md` (Rust workspace: commands, conventions, gate), `skill/AGENTS.md` (pipelines).

## Layout

| Path | Holds |
|---|---|
| `src/aidp/` | Rust cargo workspace, `schema/`, `fixtures/`, `scripts/`, `bootstrap.*`, `docs/` |
| `src/aidp-studio/` | React/Vite/Tailwind web front, embedded in Android |
| `src/aidp-android/` | Tauri/Kotlin Android native shell (`MainActivity.kt`) |
| `src/aidp-desk/` | Native `egui` desktop front (own cargo workspace) |
| `src/aidp-e2e/` | End-to-end test suite |
| `skill/` | Pipeline YAML templates, sub-agents, driver procedure (`AIDP_SKILL_ROOT`) |
| `Vault/` | Obsidian vault (`Knowledge/`, `Pipelines/`, `Reports/`) |

## Navigation

- `src/aidp` is about 100k lines of Rust: navigate it with the `graphify` skill before any broad search.
- Search with `rg` or the Grep tool, never `grep -r`: it walks `target/`.

## Skills

- Failed or blocked flow `GH-<n>`: `aidp-flow-triage`.
- Fronts `src/aidp-studio`, `src/aidp-android`, `src/aidp-desk`: `aidp-frontends-dev`.
- SQLite memory and Vault: `aidp-memory-maintenance`.

## Git

- Work on a branch in a worktree (`D:\AIDP\.worktrees\<name>` for sessions, `W:/wt/aidp/...` for
  flows); never commit to `main` directly, never edit `D:\AIDP` directly for code or templates.
- The daemon reads `D:\AIDP\skill` after a merge plus `git pull --ff-only` there.
- On this Windows host, prefix `gh` with `PATH="/d/Program Files/Git/cmd:$PATH"` (otherwise
  `git.exe: Access is denied`).

## Linux VPS

On the Linux VPS (`src/aidp/scripts/vps/README.md`), the Windows paths above do not exist:
- monorepo `~/AIDP`, skill `~/AIDP/skill`, binary `~/.aidp/bin/aidp`, vault `~/AIDP/Vault`,
  flow worktrees under `~/wt`, all variables in `~/.aidp/aidp.env`;
- `gh` and `git` run as they are, with no `PATH` prefix; scripts are bash, never PowerShell;
- the gateway is the `aidp-gateway` systemd user service (`systemctl --user restart aidp-gateway`);
- the Unity editor runs on the virtual display `:99` (`unity-editor` service): no `flow unity-focus`
  and no PlayMode scenario runs there.
