# Agent providers

## Overview

A provider runs agent conversations and streams their events. Claude Code is the provider built in;
the Google Gemini CLI is the second runner, enabled by an entry of the config (see
[Gemini runner](#gemini-runner)); `fake`, from `aidp-testkit`, replays scripted events in tests. The
legacy Workflow execution runs on Claude Code only.

A configured id can be an alias of the Claude Code runner with its own environment and model mapping:
this is how sessions are sent to another Anthropic-compatible endpoint, such as a router of free
models, while `claude` keeps the subscription. See [Claude aliases](#claude-aliases).

`aidp-agents` is a leaf crate. It does not depend on `aidp-core`.

## Contract

```rust
trait AgentProvider {
    fn id(&self) -> &str;
    fn capabilities(&self) -> Capabilities;
    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError>;
    fn validate_session_id(&self, id: &str) -> Result<(), AgentError>;
    fn on_subscription(&self) -> bool;
    fn legacy_session_key(&self) -> bool;
    fn login_probe(&self) -> Option<Command>;
    fn find_external_session(&self, home: &Path, project_path: &str, id: &str)
        -> Result<String, AgentError>;
}
```

Only `id`, `capabilities` and `start` are required; the other methods have defaults for a provider
that does not need them:

- `validate_session_id` refuses a stored session id the provider cannot resume (any safe identifier
  by default; Claude keeps its own message).
- `on_subscription` says whether the provider draws on the user's subscription (`false` by default;
  an alias of the Claude runner answers `false` once its entry sets an endpoint or a credential).
- `legacy_session_key` says whether the session id is published under the `claudeSessionId` key the
  existing clients read (`false` by default: the id is `providerSessionId`).
- `login_probe` is the command that checks the login of the provider, for the diagnostics.
- `find_external_session` finds a session of the provider's own tooling to resume it here
  (`resumeFrom` with `external`); unsupported by default.

`AgentSpec` carries everything a provider needs to start, as provider-neutral intentions. The engine
never builds a command line: each provider turns the spec into its own.

- `work_dir`, the directory the agent runs in.
- `prompt`, the user prompt.
- `persona`, passed as the system prompt.
- `model`, the resolved model id, and `effort`.
- `permission_mode`, the aidp permission mode, and `permission_policy`, how approvals are granted.
- `session_id`, the provider session to resume, and `add_dirs`, the extra directories.
- `budget_usd`, the most the agent may spend.
- `allowed_tools`, pre-approved without a prompt (never a restriction).
- `denied_tools`, the tools and permission rules the agent must not use (the autonomous deny list,
  and `AskUserQuestion` when the agent may not ask).
- `push_branch`, the only branch the agent may push to.
- `denied_shell_commands` and `denied_mcp_tools`, the host's deny rules, and the MCP definitions.
- `ask_questions`, whether the agent may ask its owner.
- environment: `AIDP_RUN`, `AIDP_STAGE`, `AIDP_BIN`.

`AgentHandle` is a synchronous event stream with session controls:

- Events are provider-neutral and typed: session start, text, thinking, tool use and result, questions, context fill, usage, turn end, rate-limit windows, permission requests, log lines and the exit. The engine acts on these only; a `Raw` event is an opaque transcript line it stores and never reads, and each provider parses its own wire format.
- `cancel()` stops the agent.
- `reply_permission()` answers a `PermissionRequest`.
- `wait()` blocks until the agent exits.
- `send_message()`, `answer_question()`, `interrupt()` and `close_input()` are everything the engine
  sends to a running agent. Each defaults to the typed `UnsupportedControl` error, which the API
  reports as a `400`; a provider implements the ones its agent can take while it runs. The engine
  holds no stdin handle and writes no wire format: the first prompt is delivered by `start`.

`Capabilities` tells the engine what a provider can do: native skills, hooks, permission host, structured output, session resume, cost reporting, and `live_input`, whether the agent takes messages and answers while it runs. The engine adapts to what is declared instead of assuming Claude behaviour.

Implementations:

- `ClaudeCodeProvider` in `aidp-gateway` runs `claude` over the injected `ProcessRunner`. It builds the whole `claude` argv from the spec (pinned by golden tests), writes the stream-json lines of every input operation, and resolves the `claude` program and its child environment (`claude_command`).
- `GeminiProvider` in `aidp-gateway` runs `gemini` over the same `ProcessRunner` and translates its events (see [Gemini runner](#gemini-runner)).
- `FakeProvider` in `aidp-testkit` plays a scripted list of events and files.

## Runner registry

A provider is never chosen by name in the engine. The gateway keeps a `RunnerRegistry` that maps each
`ProviderRunner` (the `runner` word of a config entry) to a `RunnerRegistration`:

- `runner`, the config word, and `default_id`, the id that launches it with no entry (`claude` for the
  Claude runner, none for the others);
- `factory`, which builds the `Arc<dyn AgentProvider>` of an id from its `ProviderBuild`: the id, its
  `ProviderEntry` (program, args, env, models, `unenforced_rules`) and the injected `ProcessRunner`;
- `program` and `command`, the program name the provider asks the process runner for and the function
  that builds its command (program resolution and child environment belong to the provider module).

The session manager resolves the provider of a resolved id through the registry only. A provider
registered with `SessionManager::with_provider` for an id keeps precedence over the registry, which is
how tests inject `FakeProvider`. The built-in `claude` id is the entry-less default of the Claude runner,
so the settings API reads "builtin" and "fixed runner" from the registry.

### Adding a runner

1. Add its word to `ProviderRunner` (`aidp-agents`) with its default program name.
2. Write the provider module in `aidp-gateway`: implement `AgentProvider` (and an `AgentControl`
   with the input operations it supports), and an associated `registration()` returning its
   `RunnerRegistration`.
3. Add one line to `RunnerRegistry::builtin()`: `.register(MyProvider::registration())`.
4. Declare its `Capabilities` honestly: `live_input` decides whether a follow-up reaches the running
   process; `resume` makes a follow-up possible without it (see
   [Follow-ups without live input](#follow-ups-without-live-input)).

No engine code names the runner.

## Config

Providers are configured under the `providers` key of `~/.aidp/config.json`:

```json
{
  "providers": {
    "default": "claude",
    "claude": {
      "program": "claude",
      "args": [],
      "models": { "opus": "claude-opus-5-5" }
    }
  }
}
```

- `default` names the provider used when nothing else selects one.
- `program` and `args` give the executable and its extra arguments.
- `models` maps a tier (`fable`, `opus`, `sonnet`, `haiku`) to a model id. A tier with no mapping is passed unchanged.
- `runner: "claude"` makes the id an alias of the Claude Code runner (see below); `runner: "gemini"` runs it on the Gemini CLI (see [Gemini runner](#gemini-runner)).
- `env` is added to the environment of every session of the id.
- `unenforced_rules` (`refuse`, the default, or `allow`) sets what a Gemini entry does with a launch that carries restrictions the CLI cannot enforce (see [Gemini runner](#gemini-runner)).

Check `crates/aidp-agents/src/config.rs` for the exact shape. A running daemon reads and rewrites the
`providers` and `routing` keys through [`/api/settings/providers`](gateway-api.md#provider-settings--apisettingsproviders),
with no restart.

## Claude aliases

An entry with `runner: "claude"` launches the same `claude` sessions as the built-in provider, with
the entry's `env` and `models`:

```json
{
  "providers": {
    "default": "claude",
    "free": {
      "runner": "claude",
      "env": {
        "ANTHROPIC_BASE_URL": "http://127.0.0.1:4000",
        "ANTHROPIC_AUTH_TOKEN": "<key of the endpoint>"
      },
      "models": { "fable": "auto:smart", "opus": "auto:smart", "sonnet": "auto:coding", "haiku": "auto:fast" }
    }
  }
}
```

- The endpoint must speak the Anthropic Messages API. The model ids are the endpoint's own.
- `env` is applied after the daemon strips `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN`, so the
  alias keeps its token without `AIDP_ALLOW_API_KEY`, and `claude` keeps the CLI login.
- `config.json` holds the token in clear: keep the file private.
- The session record, the events and the API carry the alias id (`free`), and a resume stays on it.
- The alias has every capability of `claude`. An entry with no `runner` is still refused at launch.
- Costs are priced from the model id: an id the price grid does not know costs zero.

A pipeline selects the alias like any provider: `provider: free` on a stage, or
`settings.providers.<role>: free` on the template. A session takes it with
`aidp gateway start --provider free` or the `provider` field of `POST /api/sessions`.

The choice is per session. It applies to native runs (one session per stage) and to free sessions.
In Workflow mode every sub-agent shares the endpoint of the driver session.

## Delegating a task

`aidp agents run` runs one task on a provider and prints the agent's final reply. A session calls it
through its shell to hand work to an agent of another provider, typically a Claude session that
gives bounded work to an alias and reads only the reply:

```
aidp agents run --provider free --agent executor --prompt-file task.md
```

- `--provider` must run on Claude Code (`claude` or an alias) or on the Gemini CLI (`runner: gemini`).
  `--model` is a tier or an id, mapped through the provider's `models` (default `sonnet`).
- `--agent <name>` appends the body of `~/.claude/agents/<name>.md` as the system prompt; on Gemini,
  which has no such flag, the body is placed in front of the task.
- The task is `--prompt`, `--prompt-file`, else stdin. The agent runs in the current directory with
  `--permission-mode` (default `acceptEdits`) and is stopped after `--timeout-secs` (default 1800).
- Stdout is the reply alone; the agent's stderr passes through. A failed or timed-out agent exits
  non-zero.
- The task does not go through the daemon: no session record, no queue, no cost line.

## Gemini runner

An entry with `runner: "gemini"` launches sessions on the Google Gemini CLI (`gemini`), selected like
any provider (stage `provider:`, `settings.providers.<role>`, native-run overrides,
`aidp gateway start --provider`, the `provider` field of `POST /api/sessions`, `aidp agents run`):

```json
{
  "providers": {
    "default": "claude",
    "gemini": {
      "runner": "gemini",
      "env": { "GOOGLE_GENAI_USE_GCA": "true" },
      "models": { "fable": "pro", "opus": "pro", "sonnet": "pro", "haiku": "flash" }
    }
  }
}
```

- The program is `gemini` unless the entry names one; `AIDP_GEMINI_BIN` (an absolute path) overrides
  the `PATH` lookup, which finds `gemini.cmd` on Windows. The entry's `args` are appended to the command.
- Authentication is the user's: sign in once with `gemini`, then give the cached Google login to the
  sessions with `GOOGLE_GENAI_USE_GCA=true` in `env`. There is no API-key path. With no
  authentication the CLI exits 41 and the session ends failed with "Gemini CLI is not authenticated".
- `models` maps a tier to a Gemini model name or alias (`auto`, `pro`, `flash`, `flash-lite`); a tier
  with no mapping is passed unchanged, so map every tier a pipeline uses.
- One run is `gemini --output-format stream-json --approval-mode <mode> [--model m] [--resume id]
  [--include-directories dirs]` with the prompt on stdin, in the working directory of the session
  and with the entry's `env`.
- The events are translated into the neutral events of the session pipeline, so a Gemini session
  shows its text, tools, usage and turn end like any session. A `result` with `status: "error"`, or any
  non-zero exit, ends the session failed with the CLI's message (the end of stderr for an exit that
  names none).
- The record carries the provider id and `providerSessionId`, the id of `init`. A session started
  with `resumeFrom` that session resumes it through `gemini --resume <id>`.

Permission modes become approval modes. In headless mode an action that needs approval is denied, so
a stage that must edit files and run commands needs `yolo`:

| aidp permission mode | `--approval-mode` |
|---|---|
| `default`, `dontAsk` | `default` |
| `acceptEdits` | `auto_edit` |
| `bypassPermissions`, `auto` | `yolo` |
| `plan` | `plan` |

The autonomous native stages ask for `bypassPermissions` first, hence `yolo`: they edit and run
commands unattended. `yolo` takes no deny rule, so the autonomous deny list is not applied on Gemini.

Each intention of the spec has one fate on Gemini:

| Intention | On Gemini |
|---|---|
| `model`, `session_id`, `add_dirs`, `permission_mode` | honoured: `--model`, `--resume`, `--include-directories`, `--approval-mode` |
| `persona` | placed in front of the prompt |
| `effort`, `budget_usd` | ignored: the CLI has no such flag |
| `allowed_tools` | ignored: a pre-approval never narrows, `yolo` approves everything and the other modes deny what is not approved |
| `ask_questions`, the `AskUserQuestion` entry of `denied_tools` | ignored: a Gemini session has no host to relay a question, so none is ever asked |
| the other entries of `denied_tools`, `push_branch` | restrictions that cannot be enforced: refused unless `unenforced_rules` is `allow` |
| `denied_shell_commands`, `denied_mcp_tools`, MCP definitions | refused |

A launch carrying a restriction that cannot be enforced is refused with an error that lists the rules
and names `unenforced_rules`. With `"unenforced_rules": "allow"` on the entry the launch proceeds and
its session opens with a log line, `gemini does not enforce these rules: ...`, so the gap is visible.
Native autonomous stages carry the autonomous deny list: a Gemini entry meant for them needs the opt-in.

```json
{ "providers": { "gemini": { "runner": "gemini", "unenforced_rules": "allow" } } }
```

Capabilities declared: structured output and resume. No native skills, no hooks, no permission host
(an agent cannot ask the owner a question or have a permission request answered, and it takes no message
while it runs: an interactive session continues in a new process, see
[Follow-ups without live input](#follow-ups-without-live-input)), and no cost (tokens are counted, the cost
stays empty). The effort and the USD budget of a launch are ignored.

A launch that carries MCP definitions (`mcpConfigId`, `mcpServers`, `strictMcpConfig`) or deny rules
(`deniedShellCommands`, `deniedMcpTools`) is refused on a Gemini provider rather than run without
them; the opt-in does not lift this. The system prompt cannot be appended, so a persona is placed in front of the prompt.

## Follow-ups without live input

A provider that declares `live_input: false` and `resume: true` (the Gemini runner) cannot take a message
while its process runs, but a conversation still continues from the UI. The engine does this for every such
provider, never by name:

- An interactive session (`autoClose` false: a UI session, `aidp gateway start --keep-open`) does not finish
  when its process exits after a good turn. It stays `running` and idle, exactly as an interactive Claude
  session between two turns: it keeps its slot in the live-session cap and the workspace lane it held, and
  clients saw the same `turn_end` events.
- A reply (`POST /api/sessions/:id/reply`, `aidp gateway reply`) starts a new process of the same provider,
  with the stored launch spec and in the same working directory, except that the prompt is the reply and
  `session_id` is the stored provider session id. Its events are appended to the same session record; the turn
  counter, usage and cost accumulate. A reply sent as soon as the `turn_end` arrives waits for the process to
  exit (two seconds at most).
- An interrupt stops the running process and keeps the session open. Cancel and daemon shutdown end a parked
  session like any other.
- A non-zero exit or an error turn ends the session `failed`, as before. A session that is not interactive
  (pipeline stages, headless runs, delegation) ends after its one turn.
- A reply is refused with `400` when a turn is running, when no provider session id was captured, when it
  carries attachments, and with the typed unsupported error when the provider has neither `live_input`
  nor `resume`.

Each new process writes its own `init`, so a session shows one `init` system event per turn.

## Resolution

The provider for a stage is the first of:

1. the stage `provider:` field,
2. the template `settings.providers.<role>`, where role is `analyzer`, `planner`, `executor` or `reviewer`,
3. the native launch's `providerByRole.<role>`, then its `provider` override,
4. `providers.default`,
5. `claude`.

Only `claude` is built in (and `fake`, registered by tests); a configured id runs on the runner its
entry declares (`claude` or `gemini`). Any other id, `codex` and `copilot` included, is refused with a message that names it: by the config loader for `providers.default`,
by `aidp validate` for the template fields, and at launch for a stage, a session or a native run.
An id declared under `providers` without an implementation passes validation and is refused at launch,
unless it is a [Claude alias](#claude-aliases) or a [Gemini entry](#gemini-runner).

Both template fields are optional and declared in `schema/pipeline.schema.json`. No shipped template uses them.

`auto` is accepted wherever an id is: at any step above it hands the choice to the
[routing matrix](#automatic-routing). An explicit id keeps its behaviour exactly.

## Automatic routing

The reserved id `auto` lets aidp choose the provider of a launch from a decision matrix, in Rust, with
no network call. It is accepted as a stage `provider:`, in `settings.providers.<role>`, as a launch or
`providerByRole` override, as `providers.default`, with `aidp gateway start --provider auto`, in the
`provider` field of `POST /api/sessions` and with `aidp agents run --provider auto`. It is not a
provider: `providers.auto` and `auto` inside a chain are refused. With no `auto` anywhere and no
`routing` key, nothing changes.

### Config

A top-level `routing` key of `~/.aidp/config.json`, read and validated with `providers`:

```json
{
  "routing": {
    "default": ["gemini", "free", "claude"],
    "claude_max_utilization": 0.95,
    "cooldown_minutes": 30,
    "rules": [
      { "name": "decisions", "when": { "roles": ["planner", "reviewer"] }, "use": ["claude", "gemini", "free"] },
      { "name": "heavy", "when": { "tiers": ["opus", "fable"] }, "use": ["claude", "gemini", "free"] },
      { "name": "mechanical", "when": { "tiers": ["haiku"] }, "use": ["free", "gemini", "claude"] },
      { "name": "big-input", "when": { "min_prompt_chars": 60000 }, "use": ["gemini", "claude", "free"] }
    ]
  }
}
```

- `default` is the chain used when no rule matches. Left out, it is the single provider
  `providers.default` (`claude` when that is `auto` or absent).
- `rules` are evaluated in order; the first rule whose every stated condition holds wins, else `default`.
  `use` is a preference chain, never empty.
- A chain naming a provider the config does not know is refused at load, with the ids; so is `auto`
  in a chain, an unknown key, and a `claude_max_utilization` outside (0, 1].
- Conditions are all optional and AND-ed; each list matches on any of its items, ignoring case:

| Condition | Matches |
|---|---|
| `roles` | the agent role: `analyzer`, `planner`, `executor`, `reviewer` or a custom agent name |
| `tiers` | the model of the launch (`fable`, `opus`, `sonnet`, `haiku`; an explicit model id matches no tier) |
| `kinds` | `stage` (a stage of a native run), `session` (a free session), `delegation` (`aidp agents run`) |
| `templates`, `stages` | the pipeline or template id, the stage name |
| `min_prompt_chars`, `max_prompt_chars` | the length of the prompt or task text, inclusive |
| `keywords` | any case-insensitive substring of the prompt or task text |

A free session is an `executor` of kind `session`. The text scanned is the prompt of the launch (for a
stage, the stage prompt, which carries its description).

### Availability and fallback

The first available provider of the chain is chosen. A provider is skipped when:

- it runs on the Claude subscription (`claude`, or a Claude alias with none of `ANTHROPIC_BASE_URL`,
  `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_API_KEY` in its `env`) and a rate-limit window the gateway tracks
  (`five_hour`, `seven_day`) is at or above `claude_max_utilization` (default 0.95) and not yet reset;
- it is in cooldown: one of its sessions ended failed with a quota or rate-limit message (a Claude
  usage limit, `RESOURCE_EXHAUSTED`, "quota", "too many requests", status 429) and fewer than
  `cooldown_minutes` (default 30) have passed. Cooldowns are kept in memory and in
  `<state dir>/provider-cooldowns.json`, so a daemon restart keeps them.

When every provider of the chain is skipped, the first one is chosen anyway and the decision says so.

A native stage routed by `auto` whose session ends on a quota error is relaunched once, fresh, on the
next available provider of its chain (its cooldown is already set). Any other failure, a stage not
routed by `auto`, and a second quota error fail the stage as before. A stage handed to an external
host (agent jobs) is routed once and is not relaunched.

`aidp agents run --provider auto` has no daemon: it reads the newest rate-limit snapshot and the
cooldown file of the gateway state dir when that dir resolves, else it applies the matrix to an empty
state. It never starts a cooldown: only the daemon sees how a session ended.

### Decision log

Every `auto` resolution appends a line to `<state dir>/routing-decisions.jsonl` (also for
`aidp agents run`), and a session also publishes the bus event `routing.decided` with the same body.
When the session ends, a second line closes it. Fields are flat, camelCase and always present
(`null` when unknown):

```json
{"event":"decision","decisionId":"7c1f…","at":"2026-11-27T10:00:00.000Z","kind":"stage","role":"planner","tier":"opus","template":"dev","stage":"plan","promptChars":4210,"rule":"decisions","chain":["claude","gemini","free"],"skipped":[{"provider":"claude","available":false,"reason":"subscription window five_hour at 97%"}],"chosen":"gemini","noneAvailable":false,"sessionId":"7c1f…","runId":"run-42"}
{"event":"outcome","decisionId":"7c1f…","at":"2026-11-27T10:03:12.000Z","sessionId":"7c1f…","provider":"gemini","outcome":"done","quotaError":false,"exitCode":0}
```

`decisionId` is the session id for a session; the outcome line carries the same id. `outcome` is the
final session status (`done`, `failed`, `cancelled`, `orphaned`). A delegation or an external-host stage
has a random `decisionId` and no `sessionId`, and no outcome line. The session record's `provider` is
the chosen id, never `auto`.

### Preview

```
aidp agents route --role planner --model opus --kind stage --template dev --stage plan --prompt-file task.md
```

prints the matched rule, the chain, the availability of each provider and the one that would be
chosen, as JSON; nothing is started or logged. `--kind` defaults to `delegation`, `--role` to
`executor`, `--model` to `sonnet`.

### Limits

- Matching sees the launch, not the work: it knows the prompt length and words, not the difficulty.
- Quota detection reads the last 400 characters of the failed session's result: a failure unrelated to
  the quota that mentions a marker word starts a cooldown. A provider that fails without a message is
  not detected.
- Only the Claude subscription windows are known; the quota of a Gemini account or an alias endpoint
  is learned from its first quota failure.
- A resume stays on the provider of the resumed session. A stage that names an explicit model id
  rather than a tier matches no `tiers` condition.

## Autonomous profile

Sessions of an autonomous native run use the `autonomous` profile: `AskUserQuestion` is not available, the permission policy is `allow` with a deny list, and the session never asks. Free autonomous sessions share the profile. See [native-execution.md](native-execution.md).

## Health

- `aidp doctor` has a `providers` check: for each configured provider, the binary is found and answers `--version`.
  A Claude alias with no `program` is probed as `claude`.
- `GET /api/diagnostics` returns a `providers` array of `{id, program, found, version}`. See [gateway-api.md](gateway-api.md).

## Testing with FakeProvider

`FakeProvider` replays a scripted sequence of events and writes the files a real agent would write (`reply.md`, declared outputs). Tests that need an agent run without an LLM, a network or a `claude` binary.

## Compatibility boundaries

Restricted launches accept `strictMcpConfig`, `mcpConfigId`, `mcpServers`, `deniedShellCommands` and
`deniedMcpTools`. An explicit empty server list disables ambient MCP configuration.
Nonempty inline server definitions are refused before a native run or flow is persisted.
Named `mcpConfigId` references resolve an in-memory configuration at session launch.
A gateway session resume inherits its parent's reference when the caller omits it; unavailable
references refuse the resumed launch before saving a new session.
Provider adapters receive an immutable snapshot; replacing the named configuration affects future
launches. Missing references fail explicitly, including after daemon restart unless the host supplies
`initialMcpConfigurations` before recovery.

Claude uses `--strict-mcp-config`; named definitions use environment placeholders in the config
argument and secret values in the child environment. Shell prefixes become both `Bash(prefix:*)`
and `Bash(rtk prefix:*)` deny rules. Named MCP tools become `mcp__server__tool` deny rules.
Existing autonomous deny rules are preserved.

Shell rules match command prefixes. They are not an OS sandbox: an absolute executable path,
another wrapper or a command absent from the list can bypass a prefix rule.

Claude `default` and `acceptEdits` launches host tool approvals over stdio, unless the launch is
headless. A headless Claude launch runs `--permission-mode dontAsk` when it asked no mode or
`default`, with no `--permission-prompt-tool`: Claude denies any tool call, edits included, that the
`permissions.allow` rules of its settings do not grant. The host owns that allowlist. aidp also denies a headless Claude
launch the verbs that publish, merge or deploy; see the [host API contract](gateway-api.md#execution-identities). A headless Claude launch also appends a denial note to its system prompt, after any persona: a denial hits one exact command, so the agent retries without an `rtk` prefix, splits compound commands or uses a dedicated tool before it reports a stage blocked. Requests of other launches appear as
serialized Allow/Deny questions. An accepted response preserves the original tool input.
Malformed or stale answers fail synchronously and leave the pending request intact.
Question replies may include `toolUseId` to bind the answer to the displayed request.
A mismatched identifier fails before consuming any request; clients omitting it remain compatible.
Session cancellation and daemon shutdown wait for the provider to confirm exit before publishing a terminal status.

Native runs honor explicit model, effort and permission-mode overrides on every stage.
An explicitly requested permission mode is never replaced by the historical fallback; a reported
mismatch stops the session and fails the stage. Requests without a permission override keep the
existing bypass-to-auto fallback, unless they are headless: those ask `dontAsk` on every stage.
