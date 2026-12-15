---
name: ai-dev-pipeline-v7
description: Workflow-native pipeline orchestrator (Unity dev, review and fix, pixel art, aidp and aidp-studio development, knowledge base) whose output lands in an Obsidian vault instead of the repo's .aidp folder. The Rust binary `aidp` compiles the pipeline into a deterministic Claude Code **Workflow** script; you run it with the `Workflow` tool. Sub-agents return schema-validated output (no reply parsing), independent stages run in parallel, executors can use git-worktree isolation, and gates pause/resume natively. Every artefact is written to `<vault>/Pipelines/<repo>/<feature>/<run_id>/` with generated index notes (frontmatter properties + wikilinks) linking runs, stages, features and repos. Triggers on /run-pipeline-v7, "lance la pipeline v7", "run pipeline v7", "ai-dev-pipeline-v7", and on questions about the AIDP vault.
min_aidp_version: 8.2.0
---

# ai-dev-pipeline v7 — Workflow-native engine, Obsidian-native output

v7 keeps v6's engine — **`aidp` is the single source of truth, the agent does not improvise**, and the
native **`Workflow`** runtime executes the run — and changes **where everything a pipeline produces
lives**: an Obsidian vault instead of the target repo's `.aidp/` folder.

- `aidp workflow emit` compiles the run into a deterministic **JavaScript Workflow script**.
- The `Workflow` tool executes it: each stage is `agent(prompt, { schema, model, isolation })`, so
  replies are **schema-validated** (no `reply.md` free-text parsing), independent stages run via
  `parallel()`, and executor stages can run in isolated **git worktrees**.
- Gates pause the run; you ask the user, then **resume** the same script.
- Every artefact lands in `<vault>/Pipelines/<repo>/<feature>/<run_id>/`, and `aidp` maintains a set of
  **generated index notes** (`_*.md`) linking runs, stages, features and repos together.

You are still a thin driver: you only run a few `aidp` commands, invoke `Workflow`, and relay gates.

## Gamedev profile

This copy of the skill serves solo Unity game development. Tools: Unity (and its MCP), Aseprite and
Pixellab (MCP), GitHub issues and PRs through `gh`, `aidp`, and graphify for the knowledge graph. No
Jira, Confluence, Sonar, CI, Teams, Mongo, SQS, Datadog, deployment, Codex or Copilot.

- Templates: `unity-implement-lite-sonnet`, `unity-review-fix-lite-hydrogen`, `unity-review-fix-lite-sonnet`,
  `unity-test-lite-sonnet` (shared recipe `templates/recipes/unity-verify.md`), `merge-review-lite-hydrogen`,
  `merge-review-lite-sonnet`, `merge-conflict`, `doc-write-lite-sonnet`, `doc-review-fix-lite-hydrogen`,
  `art-produce-lite-hydrogen`, `art-review-fix-lite-sonnet`, `art-headless-lite-hydrogen`, `art-meta`,
  `map-produce-lite-hydrogen`, `map-review-fix-lite-sonnet`, `map-headless-lite-hydrogen`,
  `audio-produce-lite-hydrogen`, `audio-review-fix-lite-sonnet` (see `docs/gamedev-content-pipelines.md`),
  `dev-aidp` (aidp itself), `dev-studio` (the `aidp-studio` front), `flow-doctor`, `issue-refine`,
  `knowledge-init`, and fragments `knowledge-read`, `knowledge-update`, `review`.
  Flows: `game-full-lite-sonnet`, `game-test-code-lite-sonnet`, `game-bug-code-lite-sonnet`, `game-doc-lite`,
  `game-art-lite`, `game-bug-art-lite`, `game-test-art-lite`, `game-map-lite`, `game-bug-map-lite`,
  `game-test-map-lite`, `game-audio-lite`.
  Archived templates and flows live in `templates/legacy/` (and `templates/legacy/flows/`, excluded from discovery).

- Memory, RAG and the game knowledge base (contracts C10, C11): read `docs/driver/vault-knowledge.md` BEFORE acting on any question about them.
- Disk: nothing is installed on C:. Skill `D:\AIDP\skill` (`AIDP_SKILL_ROOT`), binary `D:\AIDP\bin`,
  sources `D:\AIDP\src`, vault `D:\AIDP\Vault`, daemon state `D:\AIDP\gateway` (`AIDP_GATEWAY_DIR`),
  agents and commands in `<project>\.claude\`. Only `~/.claude/settings.json` (Stop hook) and
  `~/.aidp/config.json` (vault, `ci.enabled: false`) stay on C:, because Claude Code and aidp read
  them only there.
- Setup: `setup-gamedev.ps1` (`/pipeline-setup-gamedev-v7`). It builds and installs nothing.
- Linux VPS variant: `setup-gamedev.sh`. Paths there: skill `~/AIDP/skill`, binary `~/.aidp/bin`,
  vault `~/AIDP/Vault`, worktrees `~/wt`; variables in `~/.aidp/aidp.env`, loaded by `~/.bashrc`
  and the `aidp-gateway` service. On Linux, ignore the `D:\`, `W:/`, `aidp.exe` and PowerShell forms
  of this skill and use the bash forms (`src/aidp/scripts/vps/README.md`).

## Prerequisites

`aidp` must be built, on PATH and at least `min_aidp_version`. Read `docs/driver/environment.md` BEFORE acting on a failing `aidp doctor` check, a provider error or a `aidp gh` PR verb.

## Where the output goes (v7)

Artefacts land in a vault (`<vault>/Pipelines/<repo>/<feature>/<run_id>/`). Read `docs/driver/vault-knowledge.md` BEFORE acting when a command exits 4, or on any question about the vault layout, `Knowledge/` or the `_*.md` notes.

## Read BEFORE acting: situation to file

Each file is under `docs/driver/` (relative to this skill's directory). Read it in full before you act on that situation; its rules are not in this file.

| When this happens | Read BEFORE acting |
|---|---|
| Any `aidp` call exits 127 or the shell says `aidp: command not found` | `docs/driver/recovery.md` |
| A Workflow result has `status: "awaiting_plan"` or `status: "awaiting_composite"` (before `record-resume`, `workflow emit` or resuming) | `docs/driver/plan-and-composite.md` |
| A `paused` result whose `at` is a loop name or `<stage>#<task_id>`, whose envelope comes from a reviewer, or whose stage replied `needs_review` or a skills downgrade | `docs/driver/paused-and-loops.md` |
| `aidp run reconcile` prints a `warning:` or a pricing-grid line, its summary has a non-empty `scope_violations`, or a result carries `guard_findings` or a `cancelled` item | `docs/driver/reconcile-notes.md` |
| Any `aidp` command exits 4 (vault leak), a path under `Pipelines/` or `Knowledge/` is involved, or the user asks about the vault, knowledge notes, memory, RAG or graphify | `docs/driver/vault-knowledge.md` |
| `aidp doctor` fails (`aidp_on_path`, `skill_compat`, `providers`), a provider is refused, or you run a `aidp gh` PR verb, or a `verify` stage runs `cargo nextest` on Windows | `docs/driver/environment.md` |
| The user launches a native run (`aidp run exec`, `POST /api/runs`, viewer, dispatcher), asks which mode applies, or you inspect the execution plan (`aidp run plan-exec`) | `docs/driver/native-and-plan-exec.md` |
| You need the file map, the gateway, ticket or flow docs, or the v6/v4 comparison | `docs/driver/reference.md` |
| The user asks to view, change or find an `aidp memory` (global `M-N` not found in the project, title/text length limits, vault note out of sync) | `references/memory-cli.md` |

## When to invoke

- `/run-pipeline-v7 <template> [target]`
- "lance la pipeline v7 …", "run pipeline v7 …"
- Any v4-style request where the user explicitly wants the v7 (Workflow) engine — e.g. for benchmarking
  v4 vs v7.

## Procedure (do EXACTLY this)

**Set `AIDP_SKILL_ROOT` to this skill's directory for every `aidp` call below** so v7 templates (not v4)
are discovered. In the gamedev profile it is `D:\AIDP\skill`, already set as a user variable by
`setup-gamedev.ps1`. (PowerShell:
`$env:AIDP_SKILL_ROOT = "<v7 skill root>"`; bash: prefix each call with `AIDP_SKILL_ROOT=<v7 skill root>`.)

`aidp` no longer falls back to the source tree it was built from. A binary that was moved or installed
elsewhere, with no discoverable skill root, fails with an error naming `AIDP_SKILL_ROOT`: set it and retry.

Flag contract: `--workspace-root`, `--vault`, `--no-vault`, `--format` and `-v` are global, accepted before
or after the verb. `--vault` also works on the read commands (`run state|summary|reconcile|verify|record-resume`,
`progress`, `gate ...`, `scope ...`, `workflow emit|plan-status`, `cost ...`, `status`). `--format` takes
`json-compact`, `json-pretty`, `ndjson` (true one-line-per-element NDJSON) or `text`. `run summary` and
`run state` default to `text` (Markdown) and also accept `--format json-*`. Invalid enumerated values
fail at parse time with exit 2. Details: `docs/migration-LOC-39.md`.

`--workspace-root` is honoured when a pipeline id is resolved (`validate`, `pipeline expand`, `run init`,
`run start`); the process cwd no longer decides which workspace's templates are searched.

Stdout and stderr: read stdout only. It carries the machine contract (bare `run_id`, bare script path,
JSON). When you need the phase that `aidp workflow emit` prints on stderr, read stderr line by line and pick
the line whose JSON has a `phase` key; ignore every other line, and never `JSON.parse` stderr as a whole.
`RUST_LOG`, `AIDP_LOG` and `-v`/`-vv`/`-vvv` only add log lines to stderr and are for debugging.

Two behaviours to expect. When the run has no knowledge graph, `aidp workflow emit` drops the
`graphify-context` skill from every stage and prints one compile warning per stage; this is not an error.
The templates of this skill declare `graphify` instead, which stays and falls back to Grep and Read
when the repository has no graph.
Review findings may carry a `skill_rules` axis: `aidp skill-rules check` ran over the diff and its
`blocking` findings (file and line) are merged like any other axis. You never run it yourself.

### Exit 127: `aidp` not found mid-run

Read `docs/driver/recovery.md` BEFORE acting on any exit 127.

0. **Check the vault** — `aidp vault status --format json-compact`. If `configured` is `false`, tell the
   user their artefacts will land in the repo's `.aidp/pipelines/` and offer `aidp vault init --vault <path>`;
   if `ambiguity` is set, surface it (several vaults were in reach) before starting a run. One call, then
   move on — do not block the run on it.

1. **Pick template** — `aidp pipeline list --format json-compact`. Use `AskUserQuestion` to let the user
   choose. Never infer.

2. **Collect inputs** — inspect the chosen pipeline's `inputs:` (call `aidp pipeline show <id>` if needed).
   For every `kind: enum` input with a `values` list, use `AskUserQuestion` (default first/recommended).
   For a `kind: list` input, ask the user for the values and pass each with a repeated
   `--input <name>=<value>` (accumulates into an array — no hand-assembled JSON needed). If the pipeline
   also declares an optional `feature` string, pass it when the user names one — it becomes the run's
   grouping folder and the `feat/<feature>` branch.

   **Dual-mode demand (`issue` + `prompt`).** A template declaring BOTH (`unity-implement-lite-sonnet`) takes its demand
   either way, and you must pass exactly one:
   - the user named a GitHub issue → `--input issue=42`;
   - the user described the work in prose, with no issue → `--input prompt="<their request, verbatim>"
     --input feature=<short-kebab-slug>`. Pass the request **verbatim** — do not summarise or restructure
     it. Derive the slug from the request and confirm it with the user in the same `AskUserQuestion`.
   If the user gave neither, ask which mode they want before starting the run — a run with an empty
   demand compiles fine and then wastes a full pipeline. `aidp run start` (next step) validates every
   input against the pipeline's contract and **fails, naming the missing key**, rather than guessing —
   relay that failure through `AskUserQuestion` and retry; never invent a required input yourself.

   **`--inputs-file <path>`** reads a JSON object from a file and injects it on exactly the same path as
   `--inputs` — it conflicts with `--inputs`, so pass one or the other, never both. Reach for it instead
   of typing the payload on the command line whenever the content is not plain ASCII: a ticket body with
   accents passed through argv has already come out as mojibake, and a file lets you write ASCII-escaped
   JSON (`\uXXXX`) that `serde_json` decodes losslessly. `--input k=v` still layers on top either way.

3. **Start the run** — `aidp run start --pipeline <id> --target <id> [--input k=v ...] [--inputs-file
   <path>] [--approve-gate <stage> ...]` replaces `run init` + `workflow emit`: it initializes, compiles,
   and prints one JSON object — `run_id`, `run_dir`, `vault` (`{root, source}` or `null`), `script_path`,
   `awaiting_plan`, `awaiting_composite` (booleans — either can already be true on this very first call,
   e.g. when a template opens with a `type: pipeline` stage), `auto_approved_gates` (the gates this call
   pre-approved), `gates` — now **the
   gates still awaiting approval**, i.e. this pass's gates minus whatever was pre-approved (with nothing
   pre-approved the two lists are identical, so a driver that never passes `--approve-gate` sees no
   change) — and `warnings` (LOC-33): a list of init-time problems that no longer stop the run or go to
   stderr, such as an unevaluable `when:`/`gate` expression or an undeclared `--input` key. An empty list
   is normal; a non-empty one must be relayed to the user, not silently dropped. Capture
   `run_id`/`script_path`; relay `run_dir` (vault path, not derivable from the repo).
   `--pipeline` takes the pipeline **id**, not a file path.
   `aidp validate` and `aidp run start` refuse a pipeline whose `needs` graph has a cycle or an
   unresolved dependency: they exit 1 and name the stages (`cycle or unresolved dep among: [...]`).
   The fix is in the template, never a retry — relay the error to the user and stop.

4. **Run the Workflow** — invoke the `Workflow` tool with `{ scriptPath: "<script path>" }`.
   On the first call do NOT pass `resumeFromRunId`. Capture the returned `runId` and the final result
   object.

5. **Approve a gate, if one is pending** — a gate pre-approved at `run start` (via `--approve-gate` or,
   absent that flag, `AIDP_AUTO_APPROVE_GATES`) never produces `awaiting_gate` in the first place, not
   even on the very first `Workflow` call, so this step is simply never reached for it. When you are
   driving an autonomous session — no human on the other end to ask — set `AIDP_AUTO_APPROVE_GATES` to a
   comma-separated list of stage names (or `*` for every gated stage) before starting the run, and it
   gets past any gate the session is allowed to pass without ever pausing here.

   Otherwise, when the result is `{ status: "awaiting_gate", gate: "<stage>", ... }`, `AskUserQuestion`
   ("Approve stage `<stage>`?" → approve / abort) after first persisting the
   pause so it survives even if never approved. The result file is already written (step 6, before any
   `aidp` call); now run `aidp gate pending --run <run_id> --gate <stage> --workflow-run-id <runId>`.
   - **approve** → `aidp gate approve --run <run_id> --gate <stage> --workflow-run-id <runId>`. It
     records the approval, re-compiles the script (baking `__approved` in — the `agent()` calls are
     unchanged, so the cached prefix still replays), and prints the exact object to resume with:
     `{ scriptPath, resumeFromRunId, args: { approved_gates: ["<stage>"] } }`. Pass that object to
     `Workflow` verbatim. **You no longer need to re-pass every prior gate** — persisted approvals are
     baked in. Repeat from step 6 with the new result.
   - **abort** → `aidp gate abort --run <run_id> --gate <stage>`; stop; print `aidp run summary --run
     <run_id>`. The runId + pending gate are already persisted, so `/pipeline-resume-v7` later
     **re-proposes this exact gate** instead of re-running the whole pipeline.

6. **Write the result, reconcile it, then handle it — on every branch, not only `done`.** On every
   Workflow result (`done`, `awaiting_gate`, `awaiting_plan`, `awaiting_composite`, `paused`) your
   **first** action, before any `aidp` call, is to write the result object verbatim to
   `<run_dir>/workflow-result.json` (the run dir is known from `run start` / `run init`, so no `aidp`
   call is needed; this single plumbing write is exempt from the no-`Write` rule). If the background
   Workflow returned an envelope, write its `.result`. This matters because, if `aidp` is unavailable
   right after the pass, the file is the only cold-start record of the `runId` and the pending gate.
   Then run `aidp run reconcile --run <run_id> --from <run_dir>/workflow-result.json` before acting on
   `status`, followed by the branch's own `aidp run record-resume` / `aidp gate pending` call. Every
   branch carries the full `results` map, so reconcile keeps run-state truthful whether the run
   finished, paused at a gate, stopped for a plan, or failed. `aidp run record-resume --run <run_id>
   --from-result <file>` rebuilds `workflow_run_id` and `pending_gate` from that file (bare or
   `{result:{...}}`-enveloped) under the usual invariants: an approved gate is never re-opened, and an
   explicit `--workflow-run-id` / `--pending-gate` wins.
   Read `docs/driver/reconcile-notes.md` BEFORE acting when reconcile prints a `warning:` or a pricing-grid line, when its summary carries `scope_violations`, `guard_findings` or a `cancelled` item.
   - **`done`** — print the reconciled summary and stop.
   - **`awaiting_gate`** — handled in step 5 above; reconcile first, then go there.
   - **`awaiting_plan` / `awaiting_composite`** — Read `docs/driver/plan-and-composite.md` BEFORE acting (record-resume, emit, resume).
   - **`{ status: "paused", at: "<stage>", envelope: {...} }`** — a sub-agent returned
     `blocked`/`failed`/`needs_review` or asked questions. **First, always**: `aidp run record-resume
     --run <run_id> --workflow-run-id <runId>` — persist the resume anchor *before* diagnosing or
     relaying anything, the same discipline as the `awaiting_plan` branch above. This is not a gate (no
     `--pending-gate`, no `--approved-gate`), just the runId — but without it, `state.workflow_run_id`
     stays null and a later `/pipeline-resume-v7` (especially from a fresh session) has no anchor to
     resume from and falls back to re-running the whole pipeline. Do this for every `paused` subtype
     below, including a review stage's `harness_gap` pause. If `envelope.signals.transport_error === true`,
     this is a dropped connection, not a real failure: just re-run the same `Workflow` call (the cached
     prefix replays) — do not investigate. If `envelope.signals.malformed_envelope === true` instead,
     `safeAgent` (`workflow_emit.rs`) caught a *shape* problem in the rendered envelope after a
     successful call — `status`/`summary` not a string, `signals` present but not an object, or a
     `signals` fragment leaking inside the `summary` string (the case seen in production: a sub-agent's
     `signals` object got flattened into its `summary` text and blocked a whole pipeline queue). This
     guard only makes the symptom diagnosable — the flattening happens inside the agent()/Task platform,
     outside this repo, and the guard cannot fix that root cause. Treat it like any other failed
     envelope: read `envelope.summary` for which field was malformed and re-run the stage; it is not a
     transport retry. Otherwise relay `envelope.ask_user_questions` (if any) via
     `AskUserQuestion`, surface `envelope.summary`, and stop unless the user resolves the blocker. (v7 v1
     does not auto-resume mid-stage questions — re-run after the user provides what's missing.)
     For a paused loop, a paused plan task (`<stage>#<task_id>`), a reviewer pause, or a `needs_review` / skills-downgrade stage, read `docs/driver/paused-and-loops.md` BEFORE acting.


   Approved gates are persisted and baked into `__approved` on re-emit, so you only pass the **latest**
   gate in `args.approved_gates`; prior approvals stay open automatically.

### merge-review verdict stage (executor)

When you are the executor of a `verdict` stage of the `merge-review` pipeline, write only inside
`<run_dir>/verdict` — a relative `Pipelines/...` path is a vault leak and exits 2. The merge-review
is advice only: `done` (mergeable automatically) or `not-ready` (a person decides). Never
`need-fix`, never a fix.

1. Read `<run_dir>/review/findings.json` and `<run_dir>/prepare/context.json`. The findings are the
   review's verdict: copy them, never re-judge them.
2. Write `<run_dir>/verdict/result.json` as a flat object with exactly these keys: `verdict` (the
   findings verdict: `done|not-ready`), `head_sha` (the findings `head_sha`, character for
   character), `reasons` (one line per check whose `status` is not `pass`), `findings` (the
   findings array, verbatim), `pr` (the PR number).
3. Copy the review's verdict and reasons. The only override is mechanical: `not-ready` when a check
   status is not `pass`, when the five ids `evidence`, `issue`, `scope`, `fragile`, `github` are not
   all in `checks`, or when the findings `head_sha` differs from `context.head_sha`.
4. Write `memory-proposals.json` and `knowledge-proposals.json` with `{"proposals": []}` when
   nothing qualifies; otherwise the schemas in `templates/recipes/memory.md` and
   `templates/recipes/knowledge.md` (max 5 each, durable non-obvious lessons only). Empty is
   valid; never pad. Read both templates BEFORE writing: they are exact schemas, not suggestions —
   memory `refs` are `{type, id}` objects and `scope.route` is only `code|art|map|doc|tooling`,
   while a knowledge note uses `action/domain/slug/body/importance/evidence`. A memory-shaped
   object with URL refs or a non-code route is invalid and rejected at ingest.
5. Write `reply.md` last, as one JSON object: `status`, `summary`, `outputs` (absolute paths,
   string values only), `signals.verdict` mirroring the result verdict, `assumptions`,
   `follow_ups`, and `ask_user_questions` / `scope_violations` empty unless a real blocker or
   violation exists. No arrays or objects inside `outputs` values.
6. Verify before finishing: parse both JSON files, `result.json` `head_sha` equals findings and
   context character for character, `findings` deep-equals the findings array, and every
   `outputs` path exists. No GitHub write, commit or push.

Pitfalls:

- The report posted on the PR is the `merge-review.md` produced by the review stage; the verdict
  writes only `result.json`, the two proposals and `reply.md` in its own directory.
- A finding about PR process state (draft, pending checks, behind, mergeable unknown) is not a
  reason: drop it from `findings`, keep it as info in the report.
- Validate `result.json` by parsing it and deep-comparing against `findings.json` / `context.json`,
  not by eye: confirm the sha in all three files before claiming the contract holds.

### merge-review prepare stage (executor)

Runs before the review, on the same PR, which the flow guarantees is ready with its CI finished.
Collect, never judge: copy what the PR carries with its commit shas and let the review stage
decide. Write only in the stage directory.

1. Resolve the PR — explicit `pr` → else the PR linked to `issue`
   (`gh pr list --search "<n> in:body" --state open --json number`) → else the open PR of the
   current branch. None found, or the PR is closed or merged → `blocked`.
2. Base branch — the input `base_branch` when it is non-empty (a bug ticket starts from its
   parent's branch), else the repo default (`gh repo view --json defaultBranchRef`). Never
   fall back to the default when `base_branch` is set.
3. PR facts — `gh pr view <pr> --json number,title,body,headRefOid,headRefName,baseRefName,isDraft,files,commits`.
   `head_sha` = `headRefOid`; `files` = `[{path, additions, deletions}]`; `commits` oldest first.
4. Issue — `gh issue view <n>`; list every `CA-n` (and what its text implies) with its text.
5. Live status — `aidp gh pr-status <pr> --repo <repo>`, saved whole as `pr-status.json`.
   On failure write `{"error": "<message>"}` instead. `--repo` matters, see pitfalls.
6. Evidence already on the PR, each with the commit it was made on:
   - reviews (`repos/<repo>/pulls/<pr>/reviews --paginate`): a body containing
     `unity-review-summary` → `{kind:"unity-review", sha: commit_id, verdict: <done|need-fix read
     from the body>, url}`. The review `state` is not the verdict — a `COMMENTED` review carries
     `done` in its body.
   - issue comments (`repos/<repo>/issues/<pr>/comments --paginate`): headed « Revue avocat du
     diable » → `{kind:"lane-review", verdict, url, created_at}`; containing `<!-- unity-test` or
     headed by a test report → `{kind:"test", passed, url, created_at}`; containing
     `<!-- aidp:merge-review` → `{kind:"merge-review", sha: its head, verdict, url}`.
   - A comment carries no commit: give it the sha of the newest PR commit dated before its
     `created_at`. Without it the review stage reads the evidence as stale.
7. Config — `gh api "repos/<repo>/contents/.claude/unity-workflow.json?ref=<head_sha>"
   -H "Accept: application/vnd.github.raw"`; keep `language`, `contextDocs`, `scriptsRoot`,
   `testsRoot`. Absent → `language: "fr"`, `contextDocs: ["CLAUDE.md", "AGENTS.md"]`.

Write `context.json` with `repo, pr, issue, title, head_sha, branch, baseBranch, draft, files,
commits, criteria [{id,text}], evidence [...], status` (the whole `pr-status.json` object, not a
summary) and `config`, plus `pr-status.json` as saved.

Pitfalls:

- `gh pr view <n>` from a cwd that is not the repo fails with GraphQL "Could not resolve to a
  PullRequest" — pass `-R <owner>/<repo>` (and `--repo` to `pr-status`), or the run loses the PR.
- For machine-readable JSON, do not pipe the command through a filter you did not ask for.
- A PR's comment bodies are large — one test report runs 10–50 KB and the tool capture window truncates them: fetch `--paginate` to a file, then print a projection (`id`, `created_at`, marker line, `head=`/`verdict=`) with a small script. The verdict is in the tail; reading the bodies loses it.
- Keep the stage directory to its declared outputs: fetch into a scratch path outside it and delete the raw fetches, so the stage dir holds only `context.json`, `pr-status.json` and `reply.md`.
- Never write a `_`-prefixed file in the stage directory: `aidp` regenerates `_*.md` index notes.
- Use the absolute stage path; a relative `Pipelines/...` path is a vault leak (exit 2).
- `blocked` is only for a missing, closed or merged PR; never decide on draft or check state here.
- `reply.md` uses the same envelope as the other executor stages (`status`, `summary`, `outputs` as absolute paths, string values only, `signals`, `assumptions`, `follow_ups`, `ask_user_questions`). Record every choice you took in place of a question in `assumptions`; keep `ask_user_questions` empty unless a real blocker pauses the run — decide open points yourself.

### Stage reply envelope (any executor stage)

Every executor stage that writes `reply.md` is validated against `agent-reply.v4`. Shape the
envelope literally from the stage prompt's field list:

- Nested fields stay nested: `signals.escalations` is an entry **of** `signals` — never hoist it to
  the top level or add an undocumented top-level companion field; anything outside the documented
  set is a shape defect the validator rejects.
- Verify by parsing, not by eye: extract the fenced JSON and `json.loads` it before finishing; a
  misnested field survives every reread.
- A stage instruction "no title, no greeting" keeps the vault's frontmatter rule: title in the YAML
  frontmatter only, no H1 in the body.
- To correct a file written earlier in the same stage, `patch` the region: the overwrite guard can
  refuse `write_file` even after a fresh full read.

### unity-review-fix executor stage (review mode)

When you are the single `executor` of a `unity-review(-fix)-lite-*` pipeline with `fix_from: review`:

1. Setup in one shell call: `ls -d Assets ProjectSettings`, `git status --short`, `git branch --show-current`,
   `gh pr list --head <branch> --state all --json number,state,headRefOid,baseRefName`.
2. Review: read the issue and comments, `review-checklist.md`, the diff, and fetch the review threads
   (GraphQL `reviewThreads`) and the count of reviews containing `unity-review-summary` (that count + 1 is
   the round). Build the coverage table (Files/CA/T/DoD), the findings with kind/severity/`file:line`, and
   the threads.
3. Fix ONLY the blocking findings. A `major` that is not blocking is listed in the report, never
   fixed; minor findings are listed, never fixed. No blocking finding: no commit, no lane verify,
   go straight to the checks (verdict `clean`).
4. Waiting for checks: a single shell call can be capped, so do not run a 45-minute `gh pr checks --watch`.
   Loop `sleep 590; gh pr checks <pr>` instead, and confirm per run with
   `gh api repos/<o>/<r>/commits/<sha>/check-runs --jq '.check_runs[]|[.name,.status,.conclusion]|@tsv'`.
   A `skipped` wrapper run next to its `success` job is not red.
5. Lane review: write the payload `{event: "COMMENT", commit_id, body}` to a JSON file in the scratch dir and
   post it with `gh api repos/<o>/<r>/pulls/<pr>/reviews --method POST --input <file> --jq '.html_url'`. Passing it as a file avoids shell-quoting the Markdown body.
   In the body, cite identifiers as they were reported (constant names). Never rebuild an ID string from its
   pattern: you would publish an ID nobody checked.
6. Before writing `review-fix.json`, resolve every `location` to a real repo path (list the files).
   A bare file name is common in findings, and a guessed folder ends up as a false path in the output.

## Execution plan and native execution

Read `docs/driver/native-and-plan-exec.md` BEFORE acting on a native run or `aidp run plan-exec`. This skill itself always drives workflow mode.

## ABSOLUTE RULES

1. **You MUST NOT** call `Edit`, `Write`, `MultiEdit`, or non-`aidp` `Bash` yourself during a run. All
   real work happens inside the Workflow's sub-agents.
2. **You MUST NOT** hand-edit the emitted `workflow.js`. If something is wrong, fix the template and
   re-run `aidp workflow emit`.
3. **You MUST NOT** plan, analyse, write code, or review yourself — that is sub-agent work inside the
   Workflow.
4. **You MUST NOT** invent stages, reorder them, or skip the gate/resume protocol. The emitted script is
   the only source of truth.
5. **You MUST NOT** create or edit a `_*.md` note in the vault. Those are generated by `aidp`; anything
   you write there is overwritten on the next call. Fix the generator, not the note.
6. **You MUST NOT** touch ticket state or ticket text any other way than `aidp ticket …`. Tickets are
   rows of the aidp state database, not vault notes: only `aidp ticket` (or the gateway API)
   transitions or edits one, and every transition is journalled. Read with `aidp ticket show` or
   `aidp ticket list`; change with `aidp ticket status`, `aidp ticket edit`, `aidp ticket route`.
   `key:` and `service:` must remain a single safe path component (no `/`, `\`, `:`, no `..`, not
   empty, never starting with `_` or `.`, no control character, none of `[`, `]`, `|`, `#` or a
   backtick, and not a Windows reserved device name like `CON`/`NUL`/`COM1`) — `aidp ticket` refuses
   anything else; see `docs/tickets.md`.

## Files

Read `docs/driver/reference.md` BEFORE looking for the file map, the gateway, ticket or flow docs.
