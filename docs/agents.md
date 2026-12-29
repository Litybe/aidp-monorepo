# Agents and AIDP

How an agent drives AIDP, and how it develops and tests it.

## Driving AIDP

- **MCP `aidp-control`** (declared in `.mcp.json`; `aidp mcp control [--daemon-url URL]`): health, update status
  and apply, sessions (list, get, start, send), runs, tickets, flows, diagnostics. Read-mostly, nothing
  destructive. Tools and routes: `src/aidp/docs/gateway-api.md`, section "Agent control server".
- **MCP `rag_search`** (`aidp mcp rag`): search BIBLE, docs, code, notes, memories and tickets with citations.
- **CLI**: `aidp gateway ...`, `aidp ticket ...`, `aidp flow ...`; stdout is the machine contract, `--help` lists the verbs.
- **HTTP API**: `src/aidp/docs/gateway-api.md`. Prod daemon `http://127.0.0.1:3001` (`AIDP_GATEWAY_URL`,
  `AIDP_UI_TOKEN` as Bearer). Never write to prod while testing: use the dev instance.

If `gh pr merge` is blocked (the `aidp_guard` hook of an unattended session, or the permission check of the agent's
own tool), do not work around it: ask the user to merge, or to allow the command.

## Developing and testing

1. `scripts/dev.ps1 -Name NAME` (or `-Path WORKTREE`) starts an isolated instance from the worktree: daemon
   `:3002`, Vite HMR `:5174`, Desk dev with CDP on `:9222` (override with `-DaemonPort`, `-VitePort`, `-CdpPort`;
   recorded in `.aidp-dev/dev.json`, reused by `-Status` and `-Smoke`). `-Status`, `-Stop`; state in `.aidp-dev/dev.json`.
   The same actions are buttons on the Desk `/dev` page.
2. Point `AIDP_GATEWAY_URL=http://127.0.0.1:3002` to aim `aidp-control` at the dev daemon.
3. **chrome-devtools-mcp** (declared in `.mcp.json`, `--browserUrl http://127.0.0.1:9222`) drives the Desk dev:
   snapshots, clicks, console, network, screenshots.
4. `scripts/dev.ps1 -Name NAME -Smoke` (or `node scripts/smoke.mjs [--port 9222] [--out DIR]`) visits the main
   Studio routes, collects exceptions and console errors, saves one PNG per route (default `.aidp-dev/smoke`),
   prints a JSON summary `[{route, ok, errors, blocked, screenshot}]` and exits 1 when a route threw. Non-GET
   requests are refused during the run (listed under `blocked`).
5. Gate before a commit: see `src/aidp/AGENTS.md` (fmt, clippy, nextest) and `aidp-studio` (`tsc -b`, eslint, vitest).
