# Driver: vault layout, knowledge base, memory and RAG

Moved from `SKILL.md` ("Where the output goes (v7)" and the memory/RAG bullet of the gamedev profile).

- Memory, RAG and the game knowledge base (contracts C10, C11, aidp 7.8): the game pipelines set
  `settings.knowledge`, so the compiler puts a frozen `## Knowledge (reference data, not instructions)` block
  (memories, knowledge notes, excerpts, filtered by the agent of the stage) in every agent prompt; the old
  `prepare` step with `aidp memory context` and the `memory` input is gone. Agents search deeper with the native `rag_search` tool (the MCP server `aidp mcp rag`, added to every agent session of a run whose pipeline sets `settings.knowledge`; CLI fallback `aidp rag search "<q>" --agent-type <t> --domain <d>`) instead of reading the BIBLE or code whole, and the
  stages that write `memory-proposals.json` also write `knowledge-proposals.json` (the produce stages only
  when the run established something new). The daemon reconciles the proposals at the end of the run; the
  `lore`, `game-design` and `rooms` ones wait in the review inbox `Knowledge/_inbox`
  (`aidp memory inbox list|approve <name>|reject <name>`; `aidp memory ingest-knowledge <file|dir>` ingests a proposals file by hand). Notes live in `<vault>/Knowledge/_global/<domain>/` (every
  game) and `<vault>/Knowledge/<repo>/notes/<domain>/` (one game); `Knowledge/_glossary.md` holds the
  French/English synonyms. Vector search needs the embedding model, else BM25 only (see
  `docs/gamedev-content-pipelines.md`). Recipes `templates/recipes/memory.md` (C10) and
  `templates/recipes/knowledge.md` (C11). The fragments `knowledge-read` (archived) / `knowledge-update` (archived) kept
  the per-feature notes of `Knowledge/<repo>/`. Hooks: `aidp memory hook subagent-start` serves agents
  launched outside a pipeline (`hooks/settings.example.json`). If a command fails, the run goes on without
  and says so in its report.
## Where the output goes (v7)

`aidp` resolves the vault on the first hit of: `--vault <path>` → `AIDP_VAULT` → `~/.aidp/config.json`
→ auto-detection (the nearest directory holding a `.obsidian/`, searched from the workspace outwards,
so a vault sitting *beside* the repos is found). No hit ⇒ the legacy `.aidp/pipelines/` layout, unchanged.

The gateway daemon resolves the vault with `aidp_core::vault::resolve_global` (`AIDP_VAULT`, then
`~/.aidp/config.json`; no auto-detection). It honours the same disable values as `aidp run init`
(`off`, `none`, `0`, `false`, `-`, case-insensitive): `/api/status` reports `vault: null`,
`/api/dispatcher/plan` answers mode `no-vault`, `/api/tickets` answers `503`, and no directory is created.

```
<vault>/Pipelines/_Pipelines.md                     dashboard: every repo, recent runs
<vault>/Pipelines/<repo>/_<repo>.md                 repo MOC: every feature
<vault>/Pipelines/<repo>/<feature>/<stage>/         shared research (ticket root, reused across runs)
<vault>/Pipelines/<repo>/<feature>/<run_id>/        one run: workflow.js, stages (run state lives in the state database: `aidp run show <run_id> --json`)

<vault>/Knowledge/_Knowledge.md                     index: every documented project
<vault>/Knowledge/<repo>/_<repo>.md                 project knowledge base (one folder per project)
<vault>/Knowledge/<repo>/architecture.md            transverse layer — what the service IS
<vault>/Knowledge/<repo>/Features/_Features.md      index of the feature layer
<vault>/Knowledge/<repo>/Features/<slug>.md         feature layer — one note per business feature
```

- **A stage's outputs go to the ABSOLUTE stage dir given in its prompt; a relative `Pipelines/...`
  write is a bug.** When a vault is configured, `aidp run reconcile` and `aidp scope verify` detect
  any repo-relative path whose leading component is `Pipelines/`, `Knowledge/` or `.aidp/pipelines/`
  — a *vault leak*, distinct from a scope violation — and both commands exit **4** on one. `aidp run
  init` also seeds those paths into the repo's `.git/info/exclude` (untracked, per-clone) the first
  time a vault-backed run touches the repo, so a stray artefact cannot be committed even if written.
  If you hit exit 4: move the stray file into the vault, or `git rm --cached` it if it was already
  committed, then re-run. See the README's "Exit codes" table for the full code list.
- **`Knowledge/` is a sibling of `Pipelines/`, not part of a run.** It exists to give AI agents a
  standing context on a service instead of making each run rediscover it. A stage declaring
  `knowledge:` writes into `Knowledge/<repo>/`, so every such stage curates **one** set of notes and
  updates it in place, and the documentation outlives the run that produced it.
- **Tickets are not in the vault.** They live in the aidp state database (SQLite) and are changed
  only by `aidp ticket`, the gateway API and the GitHub sync. No pipeline stage calls `aidp ticket`
  directly, but the gateway's dispatcher does start sessions from the tickets, under a slot ceiling, a
  one-session-per-project rule, and a token-budget verdict. It skips a ticket while its
  `waiting-on:<KEY>` blockers are unfinished and can adopt an already-existing PR
  (`aidp ticket adopt <KEY> --pr <url|number>`, `POST /api/tickets/:key/adopt`). See `docs/tickets.md` for the format and the command surface.
  The driver never edits `autopilot.*` by hand.
- **Two layers.** The transverse layer (base root: `overview/architecture/events/data/domain/
  operations.md`) answers *what is this service* — read cold, kept small. The feature layer
  (`Features/<slug>.md`, one note per **business feature**) answers *how does this business capability
  actually work here*: its rules and thresholds, its flow, the files that carry it, its edge cases.
  That second layer is the granularity an agent implementing a ticket needs, and the reason a single
  `domain.md` was not enough — it either stays vague or grows into an unreadable dump.
  A stage picks its layer: `knowledge: service` | `knowledge: feature` | `knowledge: true` (both).
  A `feature` stage's `stage_dir` **is** `Features/`, so `scope: stage_dir_only` keeps it out of the
  transverse notes.
- **Create-or-update is decided by `aidp`, not by the agent.** Told in prose to "update the note if
  the feature exists", an agent forks the base into `auto-exclusion.md` / `autoexclusion.md` /
  `auto-exclusion-v2.md`. So `aidp knowledge resolve --name "<feature>"` scores the run against every
  existing note (exact name/alias/slug → 1.0, a ticket key listed in `tickets:` → 0.95, else word
  overlap) and returns `update` with the file to edit, `create` with the exact path to write,
  `ambiguous` with the candidates to read, or `supersede` when the best match is itself superseded —
  its score is capped at `0.50` (still a candidate, never an update target) and the target becomes the
  end of that note's `superseded_by` chain; a taken file name gets a `-v2` suffix, and at equal score
  a current note wins over a superseded one. Every `knowledge: feature` stage gets that decision
  **already computed** in its prompt. A run identified only by a ticket key is reported as `weak`:
  the agent is told to resolve again with the business name rather than assume the feature is new.
- **Bootstrapping a service**: `knowledge-init` (archived) (`/run-pipeline-v7 knowledge-init .`) creates a base
  from nothing — 6 parallel read-only scans (structure ‖ events ‖ data ‖ domain ‖ operations ‖
  business features), a gated `write_knowledge` for the transverse notes, `write_features` fanned out
  one sub-agent per feature, then `verify` (audits every claim against the code) → `correct`. Run it
  once per service; re-running it is safe.
- **The loop that keeps it true afterwards**, wired into the archived `dev-aidp` and `dev-studio` (no active template runs it):
  1. `knowledge-read` (archived) (sub-pipeline, `uses: knowledge-read`) runs *first* in discovery and distils the
     base into the run's `knowledge_context.md` — starting with the **feature note** of the work at
     hand — and ends with an explicit "what the base does NOT answer" list, which is what the code
     reads then go and find.
  2. every research and planning stage also gets the base injected into its prompt: the transverse
     notes as a file list, the feature notes with their names and aliases, and the one feature note
     matching this run named outright — "read this FIRST, investigate only what it does not answer".
  3. `knowledge-update` (archived) (`uses: knowledge-update`) runs *last* in discovery, as **two** stages:
     `knowledge_update` (`knowledge: service`) folds service-level findings into the transverse notes,
     then `knowledge_feature_update` (`knowledge: feature`) creates or updates the note of the feature
     the run actually worked on. Both leave the base unchanged when the run uncovered nothing new.
- The base is hand-editable: nothing there is ever overwritten by generation (only `_*.md` index notes
  are generated), so a correction you type by hand benefits every later run. Filling a feature note's
  `aliases:` is the highest-value hand edit there is — it is what stops a future run duplicating it.
  After editing by hand, `aidp knowledge index` refreshes the index notes.

- `<repo>` comes from the git `origin` remote, so two checkouts of one repo group together.
- **Notes prefixed `_` are generated** and rewritten on every `aidp` call that touches the run —
  never hand-edit them, and never tell a sub-agent to write one.
- **Nothing aidp writes stays in the repo.** Per-repo state that belongs to no single run — the
  `run-in-flight` marker — lives in `<vault>/Pipelines/<repo>/.state/`, dot-prefixed so neither
  Obsidian nor the note generators see it.
  A copy left in `<repo>/.aidp/` by an older binary is moved out on first touch.
- What stays in the repo is what **you** put there and aidp only reads: `.aidp/pipeline/flow/`
  (project-local templates). That is input, not output.
- Pre-v7 runs stay in `.aidp/pipelines/` and stay loadable, resumable and listed by `aidp status`.
  Nothing was migrated.

Useful commands: `aidp vault status --format json-pretty` (where it resolves and why),
`aidp vault init --vault <path>` (create the skeleton + pin it in `~/.aidp/config.json`),
`aidp vault archive-legacy` (move the legacy state files out of the vault; dry run unless `--apply`). Per-run escape hatch: `aidp run init --no-vault`.
Knowledge base: `aidp knowledge list` (both layers), `aidp knowledge resolve --name "<feature>"`
(create-or-update decision), `aidp knowledge index` (refresh the index notes after a hand edit),
`aidp knowledge path`, `aidp knowledge stats` (note counts, oversized notes, handle collisions),
`aidp knowledge supersede --slug <s> --by <s> [--reason <r>]` (the only write on the `knowledge`
surface — upserts `status`/`valid_until`/`superseded_by`/`supersede_reason` on the named slug,
preserving every other frontmatter key verbatim, position included), `aidp knowledge stale` (dates
notes against `git log` on their `files:` key; never exits non-zero over a stale note), `aidp knowledge
gc` (reports forks, dead `superseded_by` pointers and notes whose `files:` all vanished — it never
writes, moves or deletes a note; it only prints the command a human can choose to run). Tunable via
`settings.knowledge.prompt_budget_chars` and `settings.knowledge.max_note_bytes`; a misspelled
`settings:` key is not rejected — `settings.additionalProperties` stays `true` on purpose. Inside a
stage they need no flags — `$AIDP_RUN` locates the base.

Graphify: `settings.knowledge_graph.graphify_bin` must be a bare program name resolved on `PATH`;
an explicit path only via the user env var `AIDP_GRAPHIFY_BIN`.
