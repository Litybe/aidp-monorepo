# Driver: v6/v4 comparison tables and file map

Moved from `SKILL.md` ("What v7 changes vs v6", "How it differs from v4", "Files").

## What v7 changes vs v6

| Concern | v6 | v7 |
|---|---|---|
| Where artefacts live | `<repo>/.aidp/pipelines/<feature>/<run_id>/` | `<vault>/Pipelines/<repo>/<feature>/<run_id>/`, plus `<vault>/Knowledge/<repo>/` for durable service doc (transverse notes + `Features/<slug>.md`) |
| Reading a past run | open JSON/markdown in the repo tree | Obsidian: linked notes, properties, graph, search |
| Cross-repo view | none — one `.aidp/` per repo | one vault, `Pipelines/_Pipelines.md` dashboard |
| Agent summaries | only in the Workflow result file | folded into the run state (stored in the state database) |
| Repo cleanliness | run artefacts sit in the working tree | the repo only keeps config + hook markers |

## How it differs from v4 (why it is more robust)

| Concern | v4 | v7 |
|---|---|---|
| Orchestration loop | LLM "dumb driver" calls `orchestrate next` each step | deterministic JS Workflow script |
| Sub-agent reply | free-text `reply.md` → `aidp reply parse` (brittle) | `agent({schema})` schema-validated |
| Token capture | driver passes `--last-tokens` from JSONL (race-prone) | Workflow runtime accounting |
| Independent stages | strictly sequential | `parallel()` fan-out |
| Executor write isolation | reactive PostToolUse scope-check | proactive `isolation: 'worktree'` (opt-in) |
| Resume | manual re-drive | native `resumeFromRunId` (cached prefix) |
| Gates | `ask_user` action in the loop | `awaiting_gate` return + resume with `args.approved_gates` |
| Plan | prose `plan.md`, read by the next agent | `plan.json` task graph — `aidp` compiles the workflow tail from it |
| Work sharding | one label list from the model (`signals.shards`) | per-task write sets; `aidp` parallelises and serializes conflicts |

## Files

- `AGENTS.md` — essential rules; `docs/agents-reference.md` — **full agent-facing reference** (architecture, command surface, data contracts, all
  schemas, template catalog, troubleshooting). Read it when this procedure isn't enough.
- `README.md` — human onboarding.
- `templates/` — v7 pipelines (`version: 5`). Stages may add `isolation: worktree`, `fan_out:` (shard
  labels) or `plan_tasks:` (compiled from the planner's `plan.json`). Extend via `/pipeline-new-v7`.
  Archived templates are in `templates/legacy/`, ignored by discovery. `dev-aidp` and `dev-studio` (archived) were **plan-driven**. `templates/flows/` holds the flow definitions
  (the `-goal` family); `templates/recipes/` the autonomous-session recipes the daemon reads and the shared
  `unity-verify.md` (compile gate C1, EditMode/PlayMode, PlaytestDriver scenarios C2) that the `unity-*` pipelines (`unity-implement-goal`, `unity-test-and-fix-goal`) point their agents at.
- `agents/` — the 4 generic sub-agents (analyzer / planner / executor / reviewer). Extend via
  `/agent-new-v7`.
- `commands/` — the full v7 command set (`run-pipeline-v7`, `run-unity-dev-pipeline`,
  `run-pixelart-pipeline`, `pipeline-setup-gamedev-v7`, `pipeline-doctor-v7`, `pipeline-status-v7`,
  `pipeline-resume-v7`, `pipeline-validate-v7`, `pipeline-new-v7`, `agent-new-v7`).
- `hooks/` — `settings.example.json`, the one Stop hook (`aidp run summary`), merged idempotently.
  There is no pipeline-guard hook: v7 has a single
  execution path (the Workflow tool), so there is no separate "main orchestrator" session to block
  from editing files while sub-agents work. `settings.example.json` used to also install a
  PreToolUse main-agent write block and a PostToolUse `aidp scope check`, gated on
  `AIDP_RUN`/`AIDP_STAGE` being set — but those variables are only ever written into the sub-agent
  prompt text, never into the hook process's environment, so the gate could never be satisfied and
  the guard never fired. It also depended on `.aidp/active-run` + `agent-session.lock`, markers only
  `aidp orchestrate` ever wrote — and that command is gone. Both hooks were removed rather than
  re-armed on a new marker; scope is checked after the fact instead. `aidp doctor` surfaces the
  removal as `pipeline_guard_hooks_removed` (`ok: true` once no such hook is installed).
- `setup-gamedev.ps1` — what `/pipeline-setup-gamedev-v7` runs: user variables, the Stop hook, the
  aidp config, the project's agents and commands, then `aidp validate --all` and `aidp doctor`.
- Not in this skill: the JSON schemas (`schema/`, embedded in the binary, including
  `plan.schema.json` and `pipeline.schema.json`) and the `aidp` workspace itself (`aidp-cli`,
  `aidp-core`, `aidp-integrations`, `aidp-bench`, `aidp-gateway` — the resident control plane:
  headless claude sessions, automations, HTTP API + SSE for the viewer, `aidp-tickets` — the local
  ticket store behind `aidp ticket`). Both live in the aidp repository.
- `docs/gateway-api.md` — the `aidp-gateway` HTTP contract (routes, events, presets), including the
  session-to-run link (`GET /api/sessions/:id/run`, plus `session.run` and, while a Workflow run is
  in flight, `session.workflow_progress` bus events), the
  automation dry-run/trace (`POST /api/automations/:id/test`), usage aggregation (`GET /api/usage`
  with persisted rate-limit history at `GET /api/usage/rate-limit`), the per-project launch queue
  (`GET /api/queue`, `session.queued` / `session.dequeued`), the dispatcher's token-budget verdict
  (`GET /api/dispatcher/budget`), the daemon's UI-token / read-only
  auth gate (`AIDP_UI_TOKEN`, `AIDP_READ_ONLY`), the LOC-26 access policy (`AIDP_ALLOWED_ORIGINS`
  for mutating cross-origin calls and CORS, header-only tokens with no `?token=`, single-use SSE
  tokens via `POST /api/events/token`, the `X-Hub-Signature-256` webhook signature), the request-body bound (`AIDP_MAX_BODY_BYTES`,
  `413`), `GET /api/diagnostics` (doctor, hooks, the `aidpBinary` PATH-binary block, Claude login,
  state-dir size, orphaned sessions), the shell-free `claude` spawn and its `AIDP_CLAUDE_BIN` override, and the `POST /api/sessions` input
  validation (`effort` enum, `permissionMode` neutral names `ask`, `accept_edits`, `plan`, `auto`, `bypass`, `deny_unlisted` with the legacy `default`, `acceptEdits`, `bypassPermissions`, `dontAsk` accepted, `model` allow-list). It also covers the LOC-29
  bounds: `AIDP_MAX_INFLIGHT_REQUESTS` (`503` beyond it, distinct from the `413` body bound),
  bounded SSE streams (a stalled client is disconnected and one `overflow` bus event emitted), a
  tick that can answer `{"mode":"busy"}`, and a clean Ctrl-C stop of `aidp gateway serve` — see its
  `Concurrency and resource bounds — LOC-29` section. It also covers the per-ticket worktrees
  (`<vault>/Pipelines/<repo>/<KEY>/.worktree`, `GET /api/worktrees`, `worktree.*` events): the daemon
  admits one session per workspace, not per project, so `ui` sessions stay on the checkout while
  dispatcher sessions run in worktrees. `aidp gateway worktrees list|prune` inspects and sweeps them,
  and `aidp doctor` warns on Windows through the `git_longpaths` check when `core.longpaths` is not
  `true`. Read it when wiring or calling the gateway API.
**Free sessions.** `aidp gateway start --workspace project|ticket:<KEY>|scratch:<name>|path:<dir>` starts a
session outside a pipeline run (also `workspace`, `external` resume and reply `attachments` on the HTTP API). `path:` workspaces may be any existing absolute directory. Sessions in `plan` permission mode run on a
read-only lane (ceiling 3) beside a writer; a writer on a busy workspace queues as `workspace-busy`. See
`docs/gateway-api.md`.

- `docs/tickets.md` — the local ticket store (`aidp ticket`): the stored note format, the verbs
  (`new`, `list`, `show`, `render`, `edit`, `status`, `route`, `cancel`, `log`, `archive`, `sync`,
  `start`, `plan`, `dispatch`, `budget`), and where tickets live (the state database). Read it before touching a
  ticket or scripting against `aidp ticket`.
- `docs/flows.md` — the ticket workflow engine (`aidp flow validate|show|list|start|status|approve|verdict|retry|skip|pause|resume|abort`, plus action verbs such as `git-branch`; they print JSON and exit 6 on a business refusal):
  the definition format, storage under `<vault>/Pipelines/<repo>/<KEY>/flow/`, restart recovery and the
  `flow.*` bus events. Definitions live in `templates/flows/`, which is not a pipeline directory.
