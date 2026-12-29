# AGENTS.md — AIDP monorepo

Monorepo-level rules only. Each sub-project has its own AGENTS.md, loaded when you work there:
`src/aidp/AGENTS.md` (Rust workspace: commands, conventions, gate), `skill/AGENTS.md` (pipelines).

## Layout

| Path | Holds |
|---|---|
| `src/aidp/` | Rust cargo workspace, `schema/`, `fixtures/`, `scripts/`, `bootstrap.*`, `docs/` |
| `src/aidp-studio/` | React/Vite/Tailwind web front, embedded in Android |
| `src/aidp-android/` | Tauri/Kotlin Android native shell (`MainActivity.kt`) |
| `src/aidp-desk-web/` | Tauri v2 desktop shell of the Studio, binary `aidp-desk.exe` (own cargo workspace) |
| `src/aidp-launcher/` | Native `egui` launcher: runs the daemon and the fronts, applies updates (own cargo workspace) |
| `src/aidp-unity/` | Unity packages of the harness (C#): playtest driver, compile and test gates |
| `src/aidp-e2e/` | End-to-end test suite |
| `skill/` | Pipeline YAML templates, sub-agents, driver procedure (`AIDP_SKILL_ROOT`) |
| `Vault/` | Obsidian vault (`Knowledge/`, `Pipelines/`, `Reports/`) |

## Navigation

- Question on how AIDP works (what a pipeline or flow does, a command, a setting, a rule): call the MCP tool
  `rag_search` (server `aidp-rag`) with `project: "aidp-monorepo"` first, then open only the cited lines. Read the
  sources directly when it finds nothing, or to check the exact current code.
- `src/aidp` is about 100k lines of Rust: navigate it with the `graphify` skill before any broad search.
- Search with `rg` or the Grep tool, never `grep -r`: it walks `target/`.
- Workflows, failed flow, operating the daemon: `docs/workflows.md`, `docs/flow-recovery.md`,
  `docs/operations.md`.

## Skills

- Failed or blocked flow `GH-<n>`: `aidp-flow-triage`.
- Fronts `src/aidp-studio`, `src/aidp-android`, `src/aidp-desk-web`, `src/aidp-launcher`: `aidp-frontends-dev`.
- SQLite memory and Vault: `aidp-memory-maintenance`.
- Agents driving and testing AIDP (MCP control, dev instance, CDP, smoke): `docs/agents.md`.

## Git

- Work on a branch in a worktree (`W:\aidp-monorepo\.aidp\worktrees\<name>` for sessions, `W:/wt/aidp/...` for
  flows); never commit to `main` directly, never edit `D:\AIDP` directly for code or templates.
- The daemon reads `D:\AIDP\skill` after a merge plus `git pull --ff-only` there.
- On this Windows host, prefix `gh` with `PATH="/d/Program Files/Git/cmd:$PATH"` (otherwise
  `git.exe: Access is denied`).
