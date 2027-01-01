# Agent providers

## Overview

A provider runs agent conversations and streams their events. Claude Code is built in; the Google
Gemini CLI and Google's Antigravity CLI run on config entries that declare [`runner: "gemini"`](#gemini-runner) or [`runner: "antigravity"`](#antigravity-runner); `fake`, from
`aidp-testkit`, replays scripted events in tests. A config entry can also declare an
[alias](#claude-aliases) of Claude Code: the same runner on another endpoint, under its own id. The native Rust
executor and the legacy Workflow execution both run on Claude Code.

`aidp-agents` is a leaf crate: it depends on no other workspace crate, and the repository gate fails
if that changes. The Claude Code provider lives in `aidp-provider-claude` and the Gemini CLI and Antigravity CLI providers in
`aidp-provider-gemini` and `aidp-provider-antigravity`; each implements the traits below, depends on `aidp-agents` and `aidp-core`,
never on `aidp-gateway` nor on the other provider crate. The CLIs that run one process per message (Gemini, Antigravity, Hermes in `stream-json`) share their session in
`aidp-provider-stdio`: such a provider brings a `StdioDialect` (argv, stdin text, translator, messages) and its launch rules. The gateway registers them in
`builtin_providers.rs`; the gate fails when any other gateway or cli source names a provider crate.

## Contract

```rust
trait AgentProvider {
    fn id(&self) -> &str;
    fn display_name(&self) -> String;            // default: id
    fn capabilities(&self) -> Capabilities;
    fn validate_spec(&self, spec: &AgentSpec) -> Result<(), AgentError>;     // default: Ok
    fn validate_session_id(&self, id: &str) -> Result<(), AgentError>;       // default: Ok
    fn executable(&self) -> Result<PathBuf, AgentError>;                     // default: Unsupported
    fn unenforced_restrictions(&self, spec: &AgentSpec) -> Vec<String>;       // default: empty
    fn on_subscription(&self) -> bool;                                       // default: false
    fn quota_markers(&self) -> &'static [&'static str];                      // default: empty
    fn is_quota_failure(&self, text: &str) -> bool;                          // default: generic markers or quota_markers()
    fn find_session(&self, project_path: &str, id: &str) -> Result<String, AgentError>; // default: unsupported
    fn list_external_sessions(&self, project_path: &str) -> Vec<ExternalSession>;      // default: empty
    fn list_all_external_sessions(&self) -> Vec<ExternalSessionSummary>;               // default: empty
    fn login_probe_command(&self) -> Option<ProbeCommand>;                             // default: None
    fn remote_control_command(&self, name: &str, work_dir: &str) -> Result<Command, AgentError>; // default: Unsupported
    fn remote_control_url(&self, line: &str) -> Option<String>;                        // default: None
    fn workspace_files(&self) -> Vec<String>;                                          // default: empty
    fn workspace_dir(&self) -> Option<String>;                                         // default: None
    fn complete(&self, request: &CompletionRequest) -> Result<String, AgentError>;     // default: Unsupported
    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError>;
}

trait AgentControl {
    fn cancel(&self) -> Result<(), AgentError>;
    fn reply_permission(&self, id: &str, allow: bool) -> Result<(), AgentError>;
    fn wait(&self) -> Result<ExitReason, AgentError>;
    fn send_message(&self, text: &str, images: &[AgentImage]) -> Result<(), AgentError>;   // default: UnsupportedControl
    fn send_prompt(&self, text: &str) -> Result<(), AgentError>;                           // default: send_message(text, &[])
    fn interrupt(&self) -> Result<(), AgentError>;                                         // default: UnsupportedControl
    fn answer_question(&self, id: &str, answers: &[AgentAnswer]) -> Result<(), AgentError>; // default: UnsupportedControl
    fn close_input(&self) -> Result<(), AgentError>;                                       // default: UnsupportedControl
}
```

The optional methods let the gateway serve what a provider keeps outside a session without naming
it: transcripts of sessions run outside the gateway, the login probe of `GET /api/diagnostics`,
remote control, the files copied into a new worktree and the one-shot completion of the memory
hook. A provider without one gets an empty list, no probe, or `AgentError::Unsupported`.

`unenforced_restrictions` lists what the provider launches `spec` without enforcing (a provider that
refuses such a launch returns it from `validate_spec` instead). The gateway records each line as a
warning of the session record, so a missing deny rule is never silent.

Reading a run's token usage is a provider capability too: `aidp-core` defines the `UsageReader` port
(`RunPorts::usage`), and the provider implements it over its own transcripts, so core knows neither
where they live nor their format. For Claude that is `ClaudeUsageReader` in `aidp-provider-claude`,
which keeps the `AIDP_CLAUDE_PROJECTS_DIR` override (transcript listing, resume and history honour it
too, except for an entry that sets its own `CLAUDE_CONFIG_DIR`); composition roots obtain it through
`builtin_providers::usage_reader`. A run without a reader reports budget counters only.

`start` sends nothing: once the session is live the gateway sends the first message with
`send_prompt`, and records a failure as an `error` event. The gateway never writes provider wire
messages: every write goes through `AgentControl`, and the provider chooses the wire form (for
`answer_question`, a control response or a tool result). A question raised as a request
(`QuestionRequest`) is answered with that request id; the gateway attaches it to a question already
pending. When `close_input` fails or is unsupported the gateway cancels the agent instead.

`AgentSpec` is the whole launch description, provider-neutral:

- `work_dir`, `persona` (system-prompt additions), `env`.
- `model` (resolved id), `effort`, `max_budget_usd`.
- `permission_mode` (`PermissionMode`: `ask`, `accept_edits`, `plan`, `bypass`, `deny_unlisted`, `auto` on the wire, with the old `default`, `acceptEdits`, `bypassPermissions`, `dontAsk` accepted by `parse` and serde; `as_wire_str` is the neutral spelling, the Claude provider maps each mode to its own flag value) and `headless`; `PermissionMode::policy(headless)` gives the `PermissionPolicy`.
- `resume_session_id`.
- `allowed_tools` (rules in the provider's syntax), `denied_shell_commands`, `denied_mcp_tools`, `add_dirs`.
- `strict_mcp_config`, `mcp_servers`, `mcp_configuration`, `additional_mcp_configuration`.
- `ask_questions`: the agent may ask its owner.
- `autonomous` and `allowed_push_branch`: the provider applies its own deny rules.

`AgentHandle` is a synchronous event stream plus the controls above. Events (`AgentEvent`):
`SessionStarted`, `Notice`, `Text`, `Thinking`, `ToolUse`, `ToolResult`, `Question`, `QuestionRequest`, `TasksChanged`,
`ContextUsage`, `Compacted`, `BackgroundRunStarted`, `TurnEnded`, `RateLimit`, `PermissionRequest`,
`Log`, `Raw`, `Exited`.

`Capabilities` has three flags, `resume`, `fork` and `images`, all read by the gateway: a resume on a provider without it is
refused with a clear error, and a clean daemon stop orphans, instead of relaunching, a session whose
provider lacks it. A relaunch passes `AgentSpec.resume_session_id` (checked by `validate_session_id`)
and sends no prompt. The gateway assumes `TurnEnded.cost_usd` is cumulative for one agent process, not for the whole session: after a relaunch it adds the cost the record had at the relaunch, so no spend is lost (a provider that reports a session-wide total would be counted twice). A fork or a message with images on a provider without the flag is refused.

Implementations:

- `ClaudeCodeProvider` in `aidp-provider-claude` builds the `claude` argv and env, writes the stream-json lines and applies the Claude deny rules. Argv, env and stdin lines are pinned by golden tests.
- `GeminiProvider` in `aidp-provider-gemini` runs `gemini` once per message, translates its events and refuses or reports what it cannot enforce (see [Gemini runner](#gemini-runner)).
- `AntigravityProvider` in `aidp-provider-antigravity` runs `agy` once per message, always autonomous, and translates its events (see [Antigravity runner](#antigravity-runner)).
- `FakeProvider` in `aidp-testkit` plays a scripted list of events and files.

## Config

`aidp validate` fails, naming the file, when `config.json` cannot be loaded; commands that only need the
default provider warn and use the built-in defaults.

Providers are configured under the `providers` key of `~/.aidp/config.json`:

```json
{
  "providers": {
    "default": "claude",
    "claude": {
      "program": "claude",
      "args": [],
      "models": { "opus": "claude-opus-5-6" }
    },
    "free": {
      "runner": "claude",
      "env": { "ANTHROPIC_BASE_URL": "http://127.0.0.1:4000" },
      "env_from": { "ANTHROPIC_AUTH_TOKEN": "FREE_LLM_KEY" },
      "models": { "opus": "auto:smart", "sonnet": "auto:smart", "haiku": "auto:smart" }
    }
  }
}
```

- `default` names the provider used when nothing else selects one.
- `program` and `args` give the executable and the arguments placed before the provider's own flags; they are used to launch. `AIDP_CLAUDE_BIN`, `AIDP_GEMINI_BIN` and `AIDP_ANTIGRAVITY_BIN` replace the default program of the built-in `claude` provider and of an entry that names none; an alias or Gemini entry that sets its own `program` (a wrapper) keeps it, for launches and the doctor probe. The login probe, remote control and the memory one-shot of such a Claude alias still honour `AIDP_CLAUDE_BIN`. Remote control, the one-shot completion of the memory hook and the login probe run the same `program`: an absolute path is kept, one with a separator is taken from the daemon's working directory, a bare name is looked up on `PATH`.
- `models` maps a tier (`fable`, `opus`, `sonnet`, `haiku`) to a model id. A tier with no mapping is passed unchanged. Behind a free router, map every tier to the chain ranked by intelligence (`auto:smart`): it costs nothing, and a speed-ranked chain (`auto:fast`) hands stages to models too weak to follow the reply and scope rules.
- `runner` (`claude`, `gemini` or `antigravity`) makes the entry an alias of the Claude runner (see below), a [Gemini entry](#gemini-runner) or an [Antigravity entry](#antigravity-runner). An entry with no `runner` is refused at launch.
- `env` adds literal variables to every session of the id. `env_from` maps a child variable to the name
  of a variable of the daemon's environment, read at each launch; use it for tokens. The same variable
  in both is refused.
- `unenforced_rules` (`refuse`, the default, or `allow`) sets what an entry whose runner cannot enforce a restriction does with a launch that carries one (see [Gemini runner](#gemini-runner)); it is left out of the file when `refuse`.
- `claude` and `fake` are built-in ids: their entries take no `runner`, `env` or `env_from`; declare an alias under its own id.

Check `crates/aidp-agents/src/config.rs` for the exact shape.

## Editing the providers

A running daemon reads and rewrites the `providers` and `routing` keys through
[`/api/settings/providers`](gateway-api.md#provider-settings--apisettingsproviders); Studio and aidp-desk
show them as a Fournisseurs card. A save is validated as the daemon loads the file, written
atomically (`config.json.bak` keeps the previous copy, secrets included, with the permissions of the
file) and takes effect with no restart:

- A launch started after the save resolves its provider, model mapping, environment and routing from the new config.
- A session already running keeps the provider and the credentials it started with. A queued launch is
  resolved when it starts: if its provider was removed it fails, it never runs on another provider.
- A session of a provider that left the config is not resumed after a restart.
- The cooldown and the rate-limit snapshot of a removed provider are dropped.
- A hand edit of `config.json` is read at the next daemon start or the next save from the settings page.

A literal `env` value whose name holds `TOKEN`, `KEY`, `SECRET` or `PASSWORD` is never returned by the API and is
accepted from the machine of the daemon only. Put tokens in `env_from` instead: the config then holds a variable
name, which any address may edit, and the secret stays in the environment of the daemon.

## Claude aliases

An entry with `runner: "claude"` launches the same Claude Code sessions as the built-in provider, with
the entry's `env` and `models`, under its own id. Typical use: a local router of free models that speaks
the Anthropic Messages API, while `claude` keeps the CLI login.

Example: [`nejib1/Free-LLM`](https://github.com/nejib1/Free-LLM) serves `http://127.0.0.1:4000`; its key
sits in `$FREE_LLM_HOME/config.json` (default `~/.free-llm`). Export it in the daemon's environment
(`FREE_LLM_KEY`), then:

```json
{
  "providers": {
    "free": {
      "runner": "claude",
      "env": { "ANTHROPIC_BASE_URL": "http://127.0.0.1:4000" },
      "env_from": { "ANTHROPIC_AUTH_TOKEN": "FREE_LLM_KEY" },
      "models": { "fable": "auto:smart", "opus": "auto:smart", "sonnet": "auto:smart", "haiku": "auto:smart" }
    }
  }
}
```

To run Claude Code by hand against a local router, set the variables in a dedicated PowerShell window; they apply
to that window only. The key goes in `ANTHROPIC_AUTH_TOKEN`, not in `ANTHROPIC_API_KEY`. For FreeLLMAPI:

```powershell
$env:ANTHROPIC_BASE_URL = "http://127.0.0.1:31415"
$env:ANTHROPIC_AUTH_TOKEN = "<key copied from FreeLLMAPI>"
claude
```

Never run `free-llm setup claude`: it rewrites the Claude Code login settings, and `claude` would stop
using the subscription.

- The endpoint must speak the Anthropic Messages API. The model ids are the endpoint's own.
- Put tokens in `env_from`, not in `env`: `config.json` then holds no secret. A missing or empty source
  variable refuses the launch with an error naming it, never an empty token. Neither the values of `env`
  nor of `env_from` are logged, echoed in errors, stored in the session record, the stored request, the
  journal or an event: they exist only in the environment of the child.
- Credentials: an entry that sets `ANTHROPIC_BASE_URL`, `ANTHROPIC_API_KEY` or `ANTHROPIC_AUTH_TOKEN`
  keeps its own `ANTHROPIC_*` values regardless of `AIDP_ALLOW_API_KEY`, loses the other inherited
  `ANTHROPIC_*` key, and loses the variables a host Claude Code session exports (`CLAUDE_CODE_OAUTH_TOKEN`,
  `CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH`, `CLAUDE_CODE_ACCOUNT_UUID`, `CLAUDE_CODE_ORGANIZATION_UUID`,
  `CLAUDE_CODE_USER_EMAIL`, `CLAUDE_CODE_ENTRYPOINT`), which would override them. `claude`, and an alias
  that sets none of those three, strip the inherited API keys unless `AIDP_ALLOW_API_KEY=1`. A daemon-hosted terminal (`POST /api/terminals`) applies
  the same removals, plus the variables only another provider reserves.
- The session record, the events and the API carry the alias id (`free`); a resume and a restart stay on
  it. Tiers map through the alias's own `models`.
- The transcripts are Claude Code's: they are listed under `claude`, not under the alias. An alias on its
  own endpoint has no login to probe. Remote control uses the CLI login.
- Costs come from the CLI: a model id the price grid does not know costs zero.

A pipeline selects the alias like any provider: `provider: free` on a stage, or
`settings.providers.<role>: free` on the template. A session takes it with
`aidp gateway start --provider free` or the `provider` field of `POST /api/sessions`.
The choice is per session. In Workflow mode every sub-agent shares the endpoint of the driver session.

In a Claude session, the credentials of the MCP configurations of a session (variables, header credentials, URL parameters
and password, server environment; 8 characters or more) are masked the same way. Commands and
arguments are not secrets: give a credential through a variable.

### Reserved variables

A launch request (`env` of `POST /api/sessions`, a template, a flow, an automation) never sets the
variables that pick a provider's account or endpoint: only its entry does. The gateway answers `400`
naming the variable. The Claude provider reserves `ANTHROPIC_*`, `CLAUDE_CODE_USE_*`,
`CLAUDE_CODE_SKIP_*`, the six host login variables (`CLAUDE_CODE_OAUTH_TOKEN`,
`CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH`, `CLAUDE_CODE_ACCOUNT_UUID`,
`CLAUDE_CODE_ORGANIZATION_UUID`, `CLAUDE_CODE_USER_EMAIL`, `CLAUDE_CODE_ENTRYPOINT`),
`CLAUDE_CONFIG_DIR` and `AWS_BEARER_TOKEN_BEDROCK`; the Gemini provider `GEMINI_*` and `GOOGLE_*`
and the Antigravity provider `AGY_*`, `GEMINI_*` and `GOOGLE_*` (any case). The provider also drops them from the launch environment, applies its entry last, and
removes the inherited `ANTHROPIC_BASE_URL` and keys from an alias on its own endpoint. Each child
also loses the inherited variables only another registered provider reserves: a Gemini child never
sees `ANTHROPIC_*` or the host Claude login, a Claude child never sees `GEMINI_*` or `GOOGLE_*`
(a Claude entry that needs `GOOGLE_APPLICATION_CREDENTIALS` sets it in its own `env` or `env_from`). Loader
variables such as `PATH` or `LD_PRELOAD` are not filtered.

## Delegating a task

`aidp agents run` runs one task on a provider outside the daemon and prints the reply of the agent's
first turn. A session calls it through its shell to hand bounded work to an agent of another provider:

```
aidp agents run --provider free --agent executor --prompt-file task.md
```

- `--provider` is any entry with a runner. `--model` is a tier or an id, mapped through the provider's
  `models` (default `sonnet`).
- `--agent <name>` appends the body of the registered agent file (the provider's agents directory) as the system prompt.
- The task is `--prompt`, `--prompt-file`, else stdin. The agent runs headless in the current directory
  with `--permission-mode` (default `acceptEdits`) and is stopped after `--timeout-secs` (default 1800).
- Stdout is the reply alone. A failed turn, an early exit or a timeout exits non-zero with the tail of the output.
- The task does not go through the daemon: no session record, no queue, no cost line. The `env_from`
  variables are read from the environment of the `aidp` process.

## Model catalog

`AgentProvider::models` lists the models a new session may pick, each with the efforts it takes; Desk
(« Nouvelle session ») and Studio (« Nouvelle conversation ») show it through
`GET /api/providers/:id/models` and send the pair back as `model` and `effort`. Every entry builds it
the same way: its `catalog` when set, else the runner's built-in list, then the models its tiers map.

```json
{ "providers": { "hermes": { "runner": "hermes", "catalog": [
  { "id": "auto", "efforts": ["low", "high"], "defaultEffort": "low" } ] } } }
```

| Runner | Built-in list | Efforts and how they reach the CLI |
|---|---|---|
| claude | `sonnet`, `opus`, `fable` (and `haiku`, no effort); none on an alias with its own endpoint | `low medium high xhigh max`, `--effort` |
| gemini | the models of `gemini --list-models` (built-in copy, refreshed by one background run of the command per daemon) | none |
| antigravity | the models of `agy models` (built-in copy `gemini-helium`, `gemini-4-neon`, `gemini-4-carbon`, refreshed by one background run of the command per daemon); a mapped slug is split (`claude-sonnet-5-5-medium` gives `claude-sonnet-5-5` with `medium`) | `low medium high xhigh` (only efforts listed per model; built-in fallback `low medium high`), joined back into the slug (`gemini-4-neon-low`) |
| hermes | the models `hermes acp` reports (one background run per program and environment, kept 5 minutes), else those of its `config.yaml` | `none minimal low medium high xhigh max ultra`, `--reasoning` |

Hermes keeps a known effort for an unlisted model while `hermes acp` has not listed its models yet.
An effort the launched model does not list is dropped, never refused, so a pipeline stage that asks for
`xhigh` still runs on a provider without it. On antigravity a slug that already carries an effort (a tier
mapping such as `gemini-helium-high`) is launched as it is.

## Resolution

The provider for a stage is the first of:

1. the stage `provider:` field,
2. the template `settings.providers.<role>`, where role is `analyzer`, `planner`, `executor` or `reviewer`,
3. the native launch's `providerByRole.<role>`, then its `provider` override,
4. `providers.default`,
5. `claude`.

Only `claude` is built in (and `fake`, registered by tests), plus every [alias](#claude-aliases). Any
other id, `codex` and `copilot` included, is refused with a message that names it: by the config loader
for `providers.default`, by `aidp validate` for the template fields, and at launch for a stage, a session
or a native run. An id declared under `providers` without a `runner` passes validation and is refused at launch.

Both template fields are optional and declared in `schema/pipeline.schema.json`. No shipped template uses them.

`auto` is accepted wherever an id is: at any step above it hands the choice to the
[routing matrix](#automatic-routing). An explicit id keeps its behaviour exactly.

## Automatic routing

The reserved id `auto` lets aidp choose the provider of a launch from a decision matrix, in Rust, with
no network call. It is accepted as a stage `provider:`, in `settings.providers.<role>`, as a launch or
`providerByRole` override, as `providers.default`, with `aidp gateway start --provider auto`, in the
`provider` field of `POST /api/sessions` and with `aidp agents run --provider auto`. It is not a
provider: `providers.auto` and `auto` inside a chain are refused. With no `auto` anywhere and no
`routing` key, nothing changes. The `routing` key of `~/.aidp/config.json` is not the `routing` section
of `settings.yaml` (ticket routing).

### Config

```json
{
  "routing": {
    "default": ["gemini", "free", "claude"],
    "max_utilization": 0.95,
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
  in a chain, an unknown key, and a `max_utilization` outside (0, 1]. `claude_max_utilization`, the name
  an earlier release documented, is read as `max_utilization` and never written.
- A `providers` or `routing` section the daemon cannot read does not silently turn into the default
  config: the daemon stays up, logs an error, reports `providersConfig.ok: false` in `GET /api/health`
  (which turns `ok` false) and refuses every launch that depends on the config (`auto`, an alias, no
  provider named) with the parse error; only an explicit built-in provider launches. A successful
  `PUT /api/settings/providers` or a restart on a fixed file clears it.
- Conditions are all optional and AND-ed; each list matches on any of its items, ignoring case:

| Condition | Matches |
|---|---|
| `roles` | the agent role: `analyzer`, `planner`, `executor`, `reviewer` or a custom agent name |
| `tiers` | the model of the launch (`fable`, `opus`, `sonnet`, `haiku`; an explicit model id matches no tier) |
| `kinds` | `stage` (a stage of a native run), `session` (a free session), `delegation` (`aidp agents run`) |
| `templates`, `stages` | the pipeline or template id, the stage name |
| `min_prompt_chars`, `max_prompt_chars` | the length of the prompt or task text, inclusive |
| `keywords` | any case-insensitive substring of the prompt or task text |

A free session is an `executor` of kind `session`. The text scanned is the `prompt` of the launch (for
a stage, the stage prompt, which carries its description); a template launch without `prompt` has none.

### Availability and fallback

The first available provider of the chain is chosen. A provider is skipped when:

- it is on a subscription (`AgentProvider::on_subscription`: the plain Claude provider, a Claude
  alias with none of `ANTHROPIC_BASE_URL`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_API_KEY` in its
  environment, Antigravity, and a Hermes profile on `anthropic`, `antigravity`, `openai-codex` or
  `copilot`) and a rate-limit window (`five_hour`, `seven_day`) it reported is at or above
  `max_utilization` (default 0.95) and not yet reset, or its monthly cap (`requestCap`, `tokenCap`) is.
  Providers on the Claude subscription share one account: each takes the freshest snapshot any of them
  reported; one on an account of its own (Antigravity, the other Hermes profiles) only takes its own. The gateway keeps the last snapshot
  per provider; the global `gateway.rate_limit` event and `GET /api/usage/rate-limit` are unchanged;
- it is in cooldown: one of its sessions ended on a failed turn (not cancelled, not a bare non-zero exit)
  whose error text is a quota error of that provider (`AgentProvider::is_quota_failure`), fewer than `cooldown_minutes`
  (default 30) ago. A cooldown starts once: a provider already cooling down keeps its end;
- the launch is autonomous and the last budget evaluation holds it (see [tickets.md](tickets.md#budget)):
  the launch goes where the dispatcher saw room.

An autonomous launch pinned on a provider that is skipped for one of these reasons moves to the next
available provider of the chain, with the tier mapped on its models, and the decision is logged. An
interactive launch, a resumed session and a provider that refuses the launch itself keep the pinned one.

A provider recognises its quota errors itself, on the error text of a failed turn (`TurnEnded` with
`is_error`: its subtype and result, the Gemini exit message and stderr tail included), never on what the
assistant wrote. The generic phrases are `rate_limit_error`, `rate limit exceeded`, `too many requests`,
`quota exceeded`, `exceeded your current quota`, `usage limit reached`, `resource_exhausted`,
`status 429`, `http 429` and `error 429`; a bare `quota` or `rate limit` is no marker. Claude Code adds
`hour limit reached`, `weekly limit reached`, `session limit reached` and `opus limit reached`, the
Gemini CLI `exhausted your capacity` and `quota will reset`.

Cooldowns live in memory and in `<state dir>/provider-cooldowns.json`, written only when one starts or
is cleared (never on a timer, never when nothing changed), so a daemon restart keeps them.

When every provider of the chain is skipped, the first one is chosen anyway and the decision says so
(`noneAvailable`): the launch is not refused.

The provider is chosen when the launch really starts: a queued launch is routed when it replays, so
a cooldown begun while it waited counts, and only that decision is logged. A resumed session, or one
relaunched after a restart, stays on the provider of its record and is never routed again.

A native stage routed by `auto` whose session ends on a quota error is relaunched once, fresh, on the
next available provider of its chain (its cooldown is already set); see
[native-execution.md](native-execution.md). Any other failure, a stage not routed by `auto`, and a
second quota error fail the stage as before. A routed free session that hits a quota error ends as
usual: it only starts the cooldown and gets its outcome line. A stage handed to an external host
(agent jobs) is routed once and is not relaunched.

`aidp agents run --provider auto` and `aidp agents route` have no daemon: they read the newest
rate-limit snapshot and the cooldown file of the gateway state dir when that dir resolves, else they
apply the matrix to an empty state. They never start a cooldown.

### Decision log

Every `auto` resolution appends a line to `<state dir>/routing-decisions.jsonl` (also for
`aidp agents run`), and a session also publishes the bus event `routing.decided` with the same body.
When the session ends, a second line closes it. Fields are flat, camelCase and always present
(`null` when unknown); no prompt text is written, only its length:

```json
{"event":"decision","decisionId":"7c1f…","at":"2026-11-27T10:00:00.000Z","kind":"stage","role":"planner","tier":"opus","template":"dev","stage":"plan","promptChars":4210,"rule":"decisions","chain":["claude","gemini","free"],"skipped":[{"provider":"claude","available":false,"reason":"subscription window five_hour at 97%"}],"chosen":"gemini","noneAvailable":false,"sessionId":"7c1f…","runId":"run-42"}
{"event":"outcome","decisionId":"7c1f…","at":"2026-11-27T10:03:12.000Z","sessionId":"7c1f…","provider":"gemini","outcome":"done","quotaError":false,"exitCode":0}
```

`decisionId` is the session id for a session; the outcome line carries the same id, which is how the
rule that routed a session is found (the session record itself stores only the chosen provider). The
`outcome` is the final session status. A delegation or an external-host stage has a random
`decisionId`, no `sessionId` and no outcome line. The log is bounded by the detail retention
(`gateway.detail_retention_days`): the purge loop drops the lines older than that, rewriting the file
only when a line goes.

### Preview

```
aidp agents route --role planner --model opus --kind stage --template dev --stage plan --prompt-file task.md
```

prints the matched rule, the chain, the availability of each provider and the one that would be
chosen, as JSON; nothing is started or logged. `--kind` defaults to `delegation`, `--role` to
`executor`, `--model` to `sonnet`. The session manager offers the same preview, `clear_cooldown` and a
status of every provider (subscription, cooldown, reason) to the settings UI.

### Limits

- Matching sees the launch, not the work: it knows the prompt length and words, not the difficulty.
- Quota detection reads the error text of a failed turn: a provider that fails without a message, or
  with a bare non-zero exit and no failed turn, is not detected. A failed turn that quotes a precise
  marker for another reason still starts a cooldown.
- Only the subscription windows are known in advance; the quota of any other provider is learned
  from its first quota failure.

## Autonomous profile

Sessions of an autonomous native run use the `autonomous` profile: `AskUserQuestion` is not available, the permission policy is `allow` with a deny list, and the session never asks. Free autonomous sessions share the profile. See [native-execution.md](native-execution.md).

## Health

- `aidp doctor` has a `providers` check: for each configured provider, the executable a launch of it runs
  (`AIDP_CLAUDE_BIN`, the `program`, `PATH`; an alias without `program` runs `claude`) is found and answers `--version`.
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

Claude `ask` and `accept_edits` launches host tool approvals over stdio, unless the launch is
headless. A headless Claude launch runs `--permission-mode dontAsk` (`deny_unlisted`) when it asked no mode or
`ask`, with no `--permission-prompt-tool`: Claude denies any tool call, edits included, that the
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
existing bypass-to-auto fallback, unless they are headless: those ask `deny_unlisted` on every stage.

## Gemini runner

An entry with `runner: "gemini"` launches sessions on the Google Gemini CLI (`gemini`), under its own
id. There is no built-in `gemini` id: declare the entry, then select it like any provider
(`provider` of a stage or session, `aidp gateway start --provider`, `aidp agents run --provider`):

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

- The program is `gemini` unless the entry names one; `AIDP_GEMINI_BIN` (an absolute path to a
  file) wins over the default, not over a `program` the entry sets, and a bare name is looked up on `PATH`, which finds `gemini.cmd` on Windows.
  The entry's `args` go before the provider's own flags. `aidp doctor` and `GET /api/diagnostics`
  probe the same file.
- Authentication is the user's: sign in once with `gemini`, then give the cached Google login to the
  sessions with `GOOGLE_GENAI_USE_GCA=true` in `env`. Do not configure an API key as a fallback.
  Google's deprecation notice says "Login with Google" for individual AI Pro and Ultra accounts may
  no longer be served by the Gemini CLI: check it before relying on this path. With no
  authentication the CLI exits 41 and the session ends failed with "Gemini CLI is not
  authenticated". Exit 55 means the workspace is not trusted: the session ends failed and names
  `GEMINI_CLI_TRUST_WORKSPACE=true`, which the entry's `env` can set.
- `models` maps a tier to a Gemini model name or alias (`auto`, `pro`, `flash`, `flash-lite`); a tier
  with no mapping is passed unchanged, so map every tier a pipeline uses.

### One prompt per process

The Gemini CLI takes its prompt at launch and answers one turn, so the provider chains processes:

- `start` spawns nothing (a missing CLI fails there). The first message the gateway sends with
  `send_prompt` runs `gemini --output-format stream-json --approval-mode <mode> [--model m] [--resume id]
  [--include-directories dirs]` with the persona and the message on stdin, then closes stdin. No event
  flows before it.
- A good turn leaves the session waiting. The process exits, no `Exited` event is sent, and the
  gateway sees an interactive Claude session between two turns: status `running`, its slot and workspace
  lane kept. `waiting_user` is not used: it means the agent asked a question.
- A later message (`reply`) starts a new process with `--resume <provider session id>` and the message
  alone on stdin. Events, turn count and token usage go to the same session record. A message sent as
  the turn ends waits up to two seconds for the process to exit; one sent while a process still runs,
  one with attachments, and one when no session id was captured are refused with a clear error.
- A session that closes its input after a turn (`autoClose`: stages, headless runs, delegation) ends
  `done` when the process ends. A failed turn (a `result` with `status: "error"`, a non-zero exit)
  ends the session `failed` with the CLI's message, or the end of stderr for an exit that names none.
- `interrupt` stops the running process and keeps the session; `cancel` kills it, its children
  included, and ends the session `cancelled`; a resume with `resumeFrom` passes the stored provider
  session id to the first process.

### Permission modes

`--approval-mode` is chosen from the neutral mode. In headless mode an action that needs approval is
denied, and the provider has no host to ask, so `ask` and `deny_unlisted` both run in `default`.

| neutral permission mode | `--approval-mode` |
|---|---|
| `ask`, `deny_unlisted` | `default` |
| `accept_edits` | `auto_edit` |
| `bypass` | `yolo` |
| `auto` | `yolo`, only under `unenforced_rules: "allow"` (see below) |
| `plan` | `plan` |

### What it cannot enforce

Autonomous native stages ask for `bypass` first, hence `yolo`: they edit and run commands unattended,
and `yolo` takes no deny rule. AIDP's deny rules are NOT enforced on Gemini.

| Launch carries | On Gemini |
|---|---|
| `model`, `resume_session_id`, `add_dirs`, `permission_mode` (but `auto`), `env` | honoured: `--model`, `--resume`, `--include-directories`, `--approval-mode`, the child environment |
| `persona` | placed in front of the first message (the CLI has no system-prompt flag) |
| `headless` | honoured by construction: the CLI has no permission host, so what needs approval is refused at once |
| `effort`, `ask_questions` | ignored preferences: no such flag; a session has no host to relay a question |
| `max_budget_usd`, `allowed_tools`, permission mode `auto`, the autonomous profile, `allowed_push_branch` | restrictions that cannot be enforced (no cost is reported, no allowlist flag, no guarded unattended mode): refused unless the entry sets `unenforced_rules: "allow"` |
| `denied_shell_commands`, `denied_mcp_tools` | refused, whatever `unenforced_rules` says |
| `mcp_configuration` (a named configuration), `strict_mcp_config`, a non-empty `mcp_servers` | refused, whatever `unenforced_rules` says |
| the `rag` MCP server the gateway adds itself (`additional_mcp_configuration`) and its tool rule | dropped: the session runs without it and records a warning (a lost capability, never a looser rule) |

Nothing is dropped silently. A launch carrying a restriction that cannot be enforced is refused up
front, before any session record or queue row exists, with an error that lists the rules and names
`unenforced_rules`; `auto` also names `bypass` and `accept_edits` as the explicit choices. With
`"unenforced_rules": "allow"` the launch proceeds, the provider logs the rules, and the session record
carries each as a warning (`gemini does not enforce: ...`), whatever path launched it (session start,
native stage, flow, queued replay, resume); `aidp agents run` prints them on stderr. Native
autonomous stages carry the autonomous profile: a Gemini entry meant for them needs the opt-in.

When a launch is routed with `auto`, a provider whose `validate_spec` refuses the launch is skipped
like an unavailable one, with the reason (`refuses this launch: ...`) in the decision log
`skipped[]`, and the next provider of the chain runs it. An explicitly named provider is never
skipped: it refuses.

```json
{ "providers": { "gemini": { "runner": "gemini", "unenforced_rules": "allow" } } }
```

### Capabilities and limits

- Declared: resume. A permission request cannot be answered, a question cannot be asked, there is
  no fork and no images, and no cost: tokens are
  counted (`input` excludes the cached tokens, `cached` is `cache_read`), the cost stays empty.
- A session takes one message at a time; there is no live input while a turn runs.
- Watchdog: a process that prints nothing for 3 minutes at startup (an authentication prompt looks
  like silence: the message names `gemini` sign-in and `GEMINI_CLI_TRUST_WORKSPACE`), or nothing for
  30 minutes mid-turn, is killed with its process tree and the turn fails. After the CLI exited, stdout
  is read for at most 2 more seconds (a grandchild may keep the pipe open). A non-UTF-8 line is decoded
  lossily. A clean exit with no `result`, after an `error` event of severity error or with no answer and
  no tool, is a failed turn. An interrupted turn ends with a turn end whose subtype is `interrupted`
  (not an error), so turn counts and events match an interactive session.
- The values of the entry's `env` and `env_from` (8 characters or more) are masked as `<redacted>` in
  everything the provider reports: events, failure messages, the stderr tail and its debug log.
- Event translation: `init` is the session start (its `session_id` is the provider session id);
  assistant `message` chunks merge into one `Text`; `tool_use` and `tool_result` map to the tool
  events; an `error` event is a log line; `result` ends the turn; anything else is kept as a `Raw`
  event and a line that is not JSON as a log line.
- Not verified against a real CLI. The event field names (`session_id`, `content`, `stats.input`,
  `stats.cached`, `stats.output_tokens`) come from the bundled source of Gemini CLI v0.71.1 and were
  never observed on a real run.
- `login_probe_command`, remote control, external transcripts and the one-shot `complete` of the
  memory hook are not provided: the diagnostics report no login state for a Gemini entry.

## Antigravity runner

An entry with `runner: "antigravity"` launches sessions on Google's Antigravity CLI (`agy`), headless,
under its own id. Declare the entry, then select it like any provider:

```json
{
  "providers": {
    "antigravity": {
      "runner": "antigravity",
      "program": "D:\\DevTools\\agy\\agy.exe",
      "models": {
        "haiku": "gemini-helium-low",
        "sonnet": "gemini-4-carbon-medium",
        "opus": "gemini-4-neon-high",
        "fable": "gemini-4-neon-high"
      }
    }
  }
}
```

- The program is `agy` (found on `PATH`) unless the entry names one; `AIDP_ANTIGRAVITY_BIN` (an
  absolute path to a file) wins over the default, not over a `program` the entry sets. The entry's
  `args` go before the provider's own flags. `aidp doctor` and `GET /api/diagnostics` probe
  `agy --version` on the same file.
- Authentication is the user's: sign in once by running `agy` (its TUI). Auth and quota failures are
  not recognised by exit code: they surface as a `result` with a status other than `SUCCESS` and
  its error text, and the session ends failed with that text. No quota marker is known.
- `models` maps a tier to a slug printed by `agy models` (the provider refreshes its catalog with one
  background `agy models` run, timed out and killed if it hangs, falling back to its built-in list until
  then; the example maps small, medium and large to `gemini-helium-low`,
  `gemini-4-carbon-medium` and `gemini-4-neon-high`). `claude-*` slugs exist on Antigravity too. A tier
  with no mapping is passed unchanged. Quotas are separate for "Gemini Models" and "Claude and GPT
  models" (5 hours and weekly windows, see `agy usage`).
- Always autonomous: every launch passes `--dangerously-skip-permissions`, whatever the permission
  mode. `auto` and the autonomous profile are not refused; the autonomous deny list is not enforced
  and is recorded as a session warning. MCP configuration, deny rules, a spend cap (`max_budget_usd`)
  and a tool allowlist cannot be enforced and are refused like on Gemini (see
  [Launches the CLI cannot honour](#what-it-cannot-enforce)); `unenforced_rules: "allow"`
  lets the last two through. Images are refused.
- Terms of use: Google's FAQ reportedly calls wrapping `agy -p` unsupported on consumer plans. Check
  it before relying on this path.

### One prompt per process (agy)

`agy` answers one turn per process, so the provider chains processes like the Gemini one:

- argv, in this order: the entry's `args`, `--input-format stream-json --output-format stream-json
  --disable-slash-commands --dangerously-skip-permissions [--model m] [--conversation id]
  [--add-dir d]...` (one flag per directory), then `-p=` last. `-p=` is a single token that makes the
  CLI read the prompt from stdin; a bare `-p` would swallow the next token.
- stdin is one UTF-8 line `{"event":"user","message":{"content":"<persona>\n\n<message>"}}`, then
  closed. A follow-up resumes with `--conversation <conversation id>` and the message alone.
- stdout events: `init` (conversation id, model), `step_update` (`agent_response` text deltas are the
  assistant text; a `tool` step `ACTIVE` is the tool call, `DONE` or `ERROR` its result) and `result`.
  The turn succeeds or fails on `result.status` (`SUCCESS` or not), not on the exit code. Exit 1
  comes with a `result` of status `ERROR` (a bad model for instance). Exit 2 is an argument error
  (an aidp bug: the message carries the stderr tail). A clean exit with no `result` is a failure.
  A leading byte order mark and non-JSON lines are tolerated (the latter become log lines).
- Timeouts as Gemini for startup (180 s of silence); a turn is killed with its process tree after 2 hours
  without output (an inline `delegate_task` keeps the orchestrator silent while its sub-agent works).

## Working method

`AgentSpec.agentic_method` asks a provider to apply its working-method instructions (cheap skills,
light sub-agents for reading and simple work, the session orchestrates). The gateway sets it on
every session it starts and holds no text; each provider owns its text and how it injects it.

- Claude: the text goes into `--append-system-prompt`, after the persona and before the headless
  denial guidance (blank-line separated), on every start and on resume.
- Gemini: the text is prepended to the persona in the first message of a process, and omitted when
  the process resumes a provider session (`resume_session_id` set), as the conversation already
  holds it. The CLI has no flag for one-run system instructions; a rules file is never written.
- Antigravity: through the agy-fast plugin. When `<GEMINI_HOME or ~/.gemini>/config/plugins/agy-fast`
  exists, the method is written (atomically, only on change) between `<!-- aidp:agentic-method:start -->`
  and `<!-- aidp:agentic-method:end -->` in its `rules/AGENTS.local.md`, which holds the
  `trigger: always_on` frontmatter when aidp creates it; user content outside the markers is kept.
  The file is global: every Antigravity session on the machine gets the method while the plugin is
  enabled, not only aidp's. Without the plugin, or when the write fails, the text is prepended to the
  first message as for Gemini (not on resume). aidp never installs the plugin. Loading of plugin
  rules by headless `agy -p` runs has not been verified. An existing `AGENTS.local.md` that is not
  `trigger: always_on` is left untouched and the first-message fallback is used.
- Hermes: ignores it; the method comes from Hermes itself (SOUL.md), aidp injects nothing.
- `aidp agents` delegated tasks do not get it: they are sub-agents, not orchestrating sessions.

## Process tree kill

Every provider that launches a CLI (claude, gemini, antigravity, hermes) spawns it as the root of an
owned process group and stops it through `SpawnedChild::kill_tree` (`taskkill /T /F`-style walk of the
descendants on Windows, the process group on Unix). A silence
timeout, a cancel, an abort or a shutdown therefore ends the children and grandchildren too.

## Hermes runner

An entry with `runner: "hermes"` launches sessions on Nous Research's Hermes Agent CLI (`hermes`),
headless, under its own id.

```json
{
  "providers": {
    "hermes": {
      "runner": "hermes",
      "models": { "low": "auto", "medium": "auto", "high": "auto", "fabulous": "auto" }
    }
  }
}
```

- The program is `hermes` (found on `PATH`, `AIDP_HERMES_BIN` overrides it) unless the entry names
  one. Hermes keeps its config, keys and sessions in `HERMES_HOME`, by default
  `%LOCALAPPDATA%\hermes` on Windows; an entry may set another one in `env`. The entry's `args` go
  after the provider's own flags (`chat` must come first).
- `models` uses the tier keys `low`, `medium`, `high` and `fabulous`. Every tier is `auto` here: the
  endpoint (the FreeLLMAPI router at `http://127.0.0.1:31415/v1`, key read from `FREE_LLM_KEY` by
  `key_env`) is configured in Hermes's own `config.yaml`, not in aidp. A tier with no mapping is
  passed unchanged.
- A launch with no model uses the first `catalog` model, else the `medium` tier model, so a
  vendor-pinned entry never falls to Hermes's own default; with neither, no `-m` is passed.
- argv: `hermes chat --oneshot --query-file - --format stream-json --yolo --source tool [-m model]
  [--resume id]`, the prompt on stdin. Each message runs the CLI once.
- Stream: the `init` event carries an empty `session_id`; the session id (`local-` and 64 hex
  digits) arrives with the terminal `result` event, which aidp reports as a second session start.
  `tool_use` and `tool_result` carry a `tool_call_id` that pairs them. `result.exit_code` equals the
  process exit code: 0 done, 1 failed, 130 interrupted, 3 resume refused after a crashed turn (the
  message names `hermes sessions discard <id> --yes`).
- Always autonomous: `--yolo` means no approval prompt, whatever the permission mode (same disclosure
  as `--dangerously-skip-permissions` on Antigravity). The autonomous deny list and the other
  restrictions are not enforced and are refused or recorded as a session warning like on Gemini
  (see [Launches the CLI cannot honour](#what-it-cannot-enforce)).
- Resume: yes, with `--resume <session id>`. Cost: none reported, tokens only; priced from the
  entry's `prices` when set. Session listing: not read.
- Quota: `hermes usage [--provider <the entry's --provider>] --json` (20 s timeout, same program and
  `HERMES_HOME`/env as sessions), one group of windows per entry in `/api/usage/provider-quotas`.
  A non-zero exit or empty output (e.g. `freellm`) means no quota for that entry. For the `anthropic`
  provider, `Current session` and `Current week` also become the 5 h and 7 d windows of the
  subscription snapshot (`subscription` in the report); the gateway refreshes that snapshot every
  minute from it, and the Budget gauges and routing read it like a Claude-runner `rate_limit_event`.
  Hermes prints a real 1 % of these two windows as 100 % (NousResearch/hermes-agent issue 149828).
  Usage only grows within a window, so 100 % is read as 1 % unless the last known value of the same
  window was already 2 % or more.
- Verified against Hermes Agent 0.23.5 (Microsoft Store build) through FreeLLMAPI: a one-shot turn
  with a tool call, then a resumed turn.

### Hermes ACP transport

A Hermes session talks to the CLI in one of two ways, picked when the session starts by the
environment variable `AIDP_HERMES_TRANSPORT` (`acp` or `stream-json`, case-insensitive; anything else
gives the default, `acp`). To revert to the one-prompt `hermes chat --oneshot` processes, set
`AIDP_HERMES_TRANSPORT=stream-json` in the daemon's environment and restart it.

- `acp` (default): one `hermes acp` process per session (JSON-RPC on stdio, `HERMES_YOLO_MODE=1`).
  The session is opened with `session/new`, or `session/load` of the stored session id, then the
  model (`<--provider>:<model>`), the effort and the `session` edit policy are set. The start fails
  when Hermes reports another model than the requested one, or answers a request with an error.
  Of the entry's `args`, only `--provider` is used: the others are not passed to `hermes acp`.
  Interrupt sends `session/cancel` and keeps the process.
- Permissions are accepted automatically (`allow_once`); a `clarify-` card becomes a question,
  answered by its option label, else `skip`.
- Limits: a session born in ACP cannot be resumed by the stream-json transport (Hermes refuses it);
  the context size is Hermes's own estimate, capped by its window; compactions are not reported;
  the result of a background `delegate_task` arrives as events between two turns, with no turn end.

### One Hermes entry per vendor

Hermes can hold several inference providers at once (FreeLLMAPI, Anthropic through the Claude
subscription, Antigravity through the `antigravity-subscription-directsdk` plugin). Declare one aidp
entry per vendor and pin the vendor with `args`, so each entry keeps its own tier map and the routing
rules keep choosing a vendor per stage:

```json
{
  "providers": {
    "default": "hermes-claude",
    "hermes-claude": { "runner": "hermes", "args": ["--provider", "anthropic"],
      "models": { "low": "claude-haiku-5-5", "medium": "claude-sonnet-5-6", "high": "claude-opus-5-6", "fabulous": "claude-fable-5-2" } },
    "hermes-agy": { "runner": "hermes", "args": ["--provider", "antigravity"],
      "models": { "low": "claude-sonnet-5-5-medium", "medium": "gemini-helium-medium", "high": "gemini-4-neon-high", "fabulous": "gemini-4-carbon-high" } },
    "hermes-free": { "runner": "hermes", "args": ["--provider", "freellm"],
      "models": { "low": "auto:smart", "medium": "auto:smart", "high": "auto:smart", "fabulous": "auto:smart" } }
  },
  "routing": { "default": ["hermes-agy", "hermes-free", "hermes-claude", "gemini", "free", "claude"] }
}
```

- The `--provider` value is a Hermes provider name or alias (`hermes status` lists them); model ids
  are the ones that provider accepts. `-m provider:model` does not select a provider.
- A direct entry left after the Hermes ones in a chain is a fallback: it is used only while the
  Hermes entries before it are unavailable (cooldown or utilization at the maximum).
- Skills and MCP servers come from Hermes's own `config.yaml` (`skills.external_dirs`,
  `mcp_servers`), not from aidp.

## Shared skills and MCP: ~/.agents

One home read by every provider: skills in `~/.agents/skills/<name>/SKILL.md`, MCP servers in
`~/.agents/mcp.json` (Claude `.mcp.json` format). `aidp setup shared` prints the plan (dry run);
`aidp setup shared --apply` executes it and is idempotent. It exits 4 on a conflict, before any change.

- Skills: each entry of `~/.claude/skills` (except `synced`, `.trash` and links already into
  `~/.agents/skills`) is renamed into `~/.agents/skills`, then every shared skill gets a directory
  junction (symlink off Windows) in `~/.claude/skills`. A name present on both sides is a conflict:
  nothing is overwritten or deleted. Antigravity (`agy`) reads `~/.agents/skills` natively.
- MCP: a missing `~/.agents/mcp.json` is seeded from the top-level `mcpServers` of `~/.claude.json`.
  Claude is updated through `claude mcp remove|add-json --scope user` (never by writing
  `~/.claude.json`); servers only in Claude are kept. Antigravity gets
  `~/.gemini/config/mcp_config.json` rewritten (`url` becomes `serverUrl`, `type` dropped, SSE servers
  skipped with a warning, previous file saved as `.bak`). Plans list server names, never `env` or
  `headers` values.
- Limit: project skills in `<repo>/.claude/skills` are not shared yet.
- Instructions: `~/.agents/AGENTS.md` is the shared source (skipped silently when absent). Antigravity
  gets a generated copy in `~/.gemini/AGENTS.md`, headed by a `Generated by aidp setup shared` comment
  line; a destination without that header is never overwritten (warning). Claude reads it through
  `@~/.agents/AGENTS.md` in `~/.claude/CLAUDE.md`, kept by hand; the command only warns when the import
  is missing.
