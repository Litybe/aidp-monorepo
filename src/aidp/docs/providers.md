# Agent providers

## Overview

A provider runs agent conversations and streams their events. Claude Code is the only runner built
in; `fake`, from `aidp-testkit`, replays scripted events in tests. A config entry can declare an
[alias](#claude-aliases) of it: the same runner on another endpoint, under its own id. The native Rust
executor and the legacy Workflow execution both run on Claude Code.

`aidp-agents` is a leaf crate: it depends on no other workspace crate, and the repository gate fails
if that changes. The Claude Code provider lives in `aidp-provider-claude`, which implements the
traits below and depends on `aidp-agents` and `aidp-core`, never on `aidp-gateway`. The gateway
registers it in `builtin_providers.rs`; the gate fails when any other gateway source (outside its
allowlist) names the crate.

## Contract

```rust
trait AgentProvider {
    fn id(&self) -> &str;
    fn display_name(&self) -> String;            // default: id
    fn capabilities(&self) -> Capabilities;
    fn validate_spec(&self, spec: &AgentSpec) -> Result<(), AgentError>;     // default: Ok
    fn validate_session_id(&self, id: &str) -> Result<(), AgentError>;       // default: Ok
    fn executable(&self) -> Result<PathBuf, AgentError>;                     // default: Unsupported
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

Reading a run's token usage is a provider capability too: `aidp-core` defines the `UsageReader` port
(`RunPorts::usage`), and the provider implements it over its own transcripts, so core knows neither
where they live nor their format. For Claude that is `ClaudeUsageReader` in `aidp-provider-claude`,
which keeps the `AIDP_CLAUDE_PROJECTS_DIR` override; composition roots obtain it through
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

`Capabilities` has six flags. The gateway reads `resume`: a resume on a provider without it is
refused with a clear error, and a clean daemon stop orphans, instead of relaunching, a session whose
provider lacks it. A relaunch passes `AgentSpec.resume_session_id` (checked by `validate_session_id`)
and sends no prompt. The gateway assumes `TurnEnded.cost_usd` is cumulative for one agent process, not for the whole session: after a relaunch it adds the cost the record had at the relaunch, so no spend is lost (a provider that reports a session-wide total would be counted twice). The other flags are declared for callers and not read yet.

Implementations:

- `ClaudeCodeProvider` in `aidp-provider-claude` builds the `claude` argv and env, writes the stream-json lines and applies the Claude deny rules. Argv, env and stdin lines are pinned by golden tests.
- `FakeProvider` in `aidp-testkit` plays a scripted list of events and files.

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
    },
    "free": {
      "runner": "claude",
      "env": { "ANTHROPIC_BASE_URL": "http://127.0.0.1:4000" },
      "env_from": { "ANTHROPIC_AUTH_TOKEN": "FREE_LLM_KEY" },
      "models": { "opus": "auto:smart", "sonnet": "auto:coding", "haiku": "auto:fast" }
    }
  }
}
```

- `default` names the provider used when nothing else selects one.
- `program` and `args` give the executable and the arguments placed before the provider's own flags; they are used to launch (`AIDP_CLAUDE_BIN` still wins over `program`). Remote control, the one-shot completion of the memory hook and the login probe run the same `program`: an absolute path is kept, one with a separator is taken from the daemon's working directory, a bare name is looked up on `PATH`.
- `models` maps a tier (`fable`, `opus`, `sonnet`, `haiku`) to a model id. A tier with no mapping is passed unchanged.
- `runner` (`claude`) makes the entry an alias of that runner (see below). An entry with no `runner` is refused at launch.
- `env` adds literal variables to every session of the id. `env_from` maps a child variable to the name
  of a variable of the daemon's environment, read at each launch; use it for tokens. The same variable
  in both is refused.
- `claude` and `fake` are built-in ids: their entries take no `runner`, `env` or `env_from`; declare an alias under its own id.

Check `crates/aidp-agents/src/config.rs` for the exact shape.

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
      "models": { "fable": "auto:smart", "opus": "auto:smart", "sonnet": "auto:coding", "haiku": "auto:fast" }
    }
  }
}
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
  that sets none of those three, strip the inherited API keys unless `AIDP_ALLOW_API_KEY=1`.
- The session record, the events and the API carry the alias id (`free`); a resume and a restart stay on
  it. Tiers map through the alias's own `models`.
- The transcripts are Claude Code's: they are listed under `claude`, not under the alias. An alias on its
  own endpoint has no login to probe. Remote control uses the CLI login.
- Costs come from the CLI: a model id the price grid does not know costs zero.

A pipeline selects the alias like any provider: `provider: free` on a stage, or
`settings.providers.<role>: free` on the template. A session takes it with
`aidp gateway start --provider free` or the `provider` field of `POST /api/sessions`.
The choice is per session. In Workflow mode every sub-agent shares the endpoint of the driver session.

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
