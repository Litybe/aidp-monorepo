# PR 70 port ledger

PR 70 (`origin/ccr-16d1cd88-ech34n`, 17 commits over the merge base `f6cc953`) made the gateway multi-provider.
This branch got the same features on its own provider-agnostic architecture, in four stages, then recorded
PR 70 as merged (`merge -s ours`: the tree of this branch is kept exactly). The ledger classifies every path
of `git diff --name-status f6cc953..origin/ccr-16d1cd88-ech34n` (250 paths).

- **PORTED**: the content of the file is on this branch, at the same path or at the path named; the stage is the first
  one that touched it (1 aliases, 2 Gemini, 3 routing, 4 settings API, cards, skill, docs, version).
- **SUPERSEDED**: the feature exists here in another shape (named), or the change belongs to PR 70's refactor of the provider contract,
  which this branch does not take: it keeps the `AgentControl` handle, the `AgentEvent` stream and one crate per provider
  (`aidp-provider-claude`, `aidp-provider-gemini`) instead of PR 70's gateway-side Claude translation, runner registry and
  `send_prompt` contract.
- **DROPPED**: not carried, with the reason.

Counts: PORTED 139, SUPERSEDED 108, DROPPED 3.

## Dropped

- `crates/aidp-gateway/tests/fixtures/gemini/follow_up.jsonl`: covered by `aidp-provider-gemini/tests/unit/gemini_turns_tests.rs` and `gemini_events_tests.rs`, which build these streams inline; fixtures of THEIRS gateway-side translator; no test of OURS reads them.
- `crates/aidp-gateway/tests/fixtures/gemini/init_only.jsonl`: covered by `aidp-provider-gemini/tests/unit/gemini_turns_tests.rs` and `gemini_events_tests.rs`, which build these streams inline; fixtures of THEIRS gateway-side translator; no test of OURS reads them.
- `crates/aidp-gateway/tests/fixtures/gemini/no_init.jsonl`: covered by `aidp-provider-gemini/tests/unit/gemini_turns_tests.rs` and `gemini_events_tests.rs`, which build these streams inline; fixtures of THEIRS gateway-side translator; no test of OURS reads them.

Nothing else is dropped. Behaviours of PR 70 that have no counterpart, because the contract that needed them does not exist here:
`Capabilities.live_input` (the Gemini provider keeps its session open between turns itself), the gateway-side `init` system
event constants (`INIT_EVENT_SUBTYPE`, `PERMISSION_MODE_KEY`: the provider reports `SessionStarted`), `RunnerRegistry` (the
runner set is the `ProviderRunner` enum and `ProvidersConfig::validate`), `Resolved.env` (the entry's environment is resolved at launch
by `ProviderEntry::resolved_env`, so `env_from` never travels through a resolved value).

## Items earlier stages left for stage 3 or 4, resolved

| Item | Resolution |
|---|---|
| Settings API `GET`/`PUT /api/settings/providers`, route preview, cooldown reset, capability `providerSettings` | Ported (stage 4): `crates/aidp-gateway/src/provider_settings*.rs`, `provider_config_file.rs`, `settings_routes.rs`; validation is `ProvidersConfig`'s, `env_from`, `unenforced_rules`, `max_utilization`, `cooldown_minutes` are in the view and the input |
| Hot reload of the running daemon | Ported (stage 4): `SessionManager::set_providers_config`; the native-run stage resolution and the providers health report read the same snapshot |
| Studio card, Desk card | Ported (stage 4) with the `env_from` rows |
| Setup skill `.claude/skills/aidp-providers-setup` | Ported (stage 4), `env_from` for the router key |
| `skill/docs/agents-reference.md` | Ported (stage 4) with the neutral permission mode names and the Gemini follow-up behaviour of this branch (it is in this monorepo, not external) |
| `docs/gateway-api.md` provider settings section, capability line, reply and interrupt hunks, `docs/providers.md` | Ported (stage 4; the reply and interrupt hunks came with stage 2) |
| `docs/development.md` (`agent_process_runner.rs`) | Superseded: it already names `aidp-provider-claude/src/claude_runner.rs` |
| Workspace version | 8.0.0 (not 7.17.0): this branch changes the session status vocabulary, the neutral permission mode names the gateway emits, the state database migrations 0011 to 0022 and the purge of old detail |

## Mechanical check

For each path added by PR 70 (`A`), either the same path exists on this branch or a row below names where the content went; the generator
that built this table failed on an unmapped absent path. Present paths were compared with `git show HEAD:<path>` and the file is
marked identical to PR 70 when equal.

## Paths

| St | Path | Class | Where / how | Note |
|---|---|---|---|---|
| A | `.claude/skills/aidp-providers-setup/SKILL.md` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| M | `skill/docs/agents-reference.md` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| M | `src/aidp-desk/src/main.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| M | `src/aidp-desk/src/pages/issue/timeline.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port); identical |
| M | `src/aidp-desk/src/pages/mod.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| M | `src/aidp-desk/src/pages/settings.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `src/aidp-desk/src/pages/settings_providers.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `src/aidp-desk/src/providers.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `src/aidp-studio/src/api/types/providers.ts` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `src/aidp-studio/src/pages/settings/ProvidersCard.test.tsx` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `src/aidp-studio/src/pages/settings/ProvidersCard.tsx` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `src/aidp-studio/src/pages/settings/RoutePreviewPanel.tsx` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| M | `src/aidp-studio/src/pages/settings/SettingsPage.tsx` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `src/aidp-studio/src/pages/settings/providersDraft.test.ts` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `src/aidp-studio/src/pages/settings/providersDraft.ts` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `src/aidp-studio/src/pages/settings/providersFixture.ts` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `src/aidp-studio/src/pages/settings/providersParts.tsx` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| M | `src/aidp-studio/src/pages/settings/queries.ts` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| M | `aidp/Cargo.lock` | PORTED | same path | stage 4: regenerated for 8.0.0 |
| M | `aidp/Cargo.toml` | PORTED | same path | stage 4: 8.0.0 instead of 7.17.0 (see the version note) |
| M | `crates/aidp-agents/src/config.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| M | `crates/aidp-agents/src/handle.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-agents/src/lib.rs` | SUPERSEDED | same path, feature part only | stage 1 (aliases): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `crates/aidp-agents/src/models/agent_handle.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-agents/src/models/agent_spec.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-agents/src/models/capabilities.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-agents/src/models/constants/mod.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| A | `crates/aidp-agents/src/models/constants/permission_mode.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-agents/src/models/constants/routing.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-agents/src/models/constants/session.rs` | SUPERSEDED | `aidp-provider-claude`, `aidp-provider-gemini` `validate_session_id` (`MAX_SESSION_ID_CHARS` check in each provider) | session id validation lives in each provider crate |
| A | `crates/aidp-agents/src/models/context_reading.rs` | SUPERSEDED | `aidp-agents/src/models/agent_handle.rs`, `agent_image.rs`, `agent_answer.rs`, `rate_limit_window.rs`, `rate_window_signal.rs`, `enums/agent_event.rs` | THEIRS models a send_prompt/turn contract; OURS keeps the AgentControl handle and AgentEvent stream |
| M | `crates/aidp-agents/src/models/enums/agent_error.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-agents/src/models/enums/agent_event.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-agents/src/models/enums/gemini_approval_mode.rs` | PORTED | `aidp-provider-gemini/src/models/enums/gemini_approval_mode.rs` | stage 2 |
| M | `crates/aidp-agents/src/models/enums/mod.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| A | `crates/aidp-agents/src/models/enums/provider_runner.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| A | `crates/aidp-agents/src/models/enums/route_kind.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-agents/src/models/enums/unenforced_rules.rs` | PORTED | same path (adapted) | stage 2 (Gemini) |
| A | `crates/aidp-agents/src/models/message_image.rs` | SUPERSEDED | `aidp-agents/src/models/agent_handle.rs`, `agent_image.rs`, `agent_answer.rs`, `rate_limit_window.rs`, `rate_window_signal.rs`, `enums/agent_event.rs` | THEIRS models a send_prompt/turn contract; OURS keeps the AgentControl handle and AgentEvent stream |
| M | `crates/aidp-agents/src/models/mod.rs` | SUPERSEDED | same path, feature part only | stage 3 (routing): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| A | `crates/aidp-agents/src/models/provider_availability.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| M | `crates/aidp-agents/src/models/provider_entry.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| A | `crates/aidp-agents/src/models/provider_signals.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| M | `crates/aidp-agents/src/models/providers_config.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-agents/src/models/question_answer.rs` | SUPERSEDED | `aidp-agents/src/models/agent_handle.rs`, `agent_image.rs`, `agent_answer.rs`, `rate_limit_window.rs`, `rate_window_signal.rs`, `enums/agent_event.rs` | THEIRS models a send_prompt/turn contract; OURS keeps the AgentControl handle and AgentEvent stream |
| A | `crates/aidp-agents/src/models/quota_update.rs` | SUPERSEDED | `aidp-agents/src/models/agent_handle.rs`, `agent_image.rs`, `agent_answer.rs`, `rate_limit_window.rs`, `rate_window_signal.rs`, `enums/agent_event.rs` | THEIRS models a send_prompt/turn contract; OURS keeps the AgentControl handle and AgentEvent stream |
| A | `crates/aidp-agents/src/models/quota_window.rs` | SUPERSEDED | `aidp-agents/src/models/agent_handle.rs`, `agent_image.rs`, `agent_answer.rs`, `rate_limit_window.rs`, `rate_window_signal.rs`, `enums/agent_event.rs` | THEIRS models a send_prompt/turn contract; OURS keeps the AgentControl handle and AgentEvent stream |
| A | `crates/aidp-agents/src/models/rate_window_signal.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| M | `crates/aidp-agents/src/models/resolved.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-agents/src/models/route_request.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-agents/src/models/routing_conditions.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-agents/src/models/routing_config.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-agents/src/models/routing_decision.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-agents/src/models/routing_rule.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-agents/src/models/session_info.rs` | SUPERSEDED | `aidp-agents/src/models/agent_handle.rs`, `agent_image.rs`, `agent_answer.rs`, `rate_limit_window.rs`, `rate_window_signal.rs`, `enums/agent_event.rs` | THEIRS models a send_prompt/turn contract; OURS keeps the AgentControl handle and AgentEvent stream |
| A | `crates/aidp-agents/src/models/turn_report.rs` | SUPERSEDED | `aidp-agents/src/models/agent_handle.rs`, `agent_image.rs`, `agent_answer.rs`, `rate_limit_window.rs`, `rate_window_signal.rs`, `enums/agent_event.rs` | THEIRS models a send_prompt/turn contract; OURS keeps the AgentControl handle and AgentEvent stream |
| A | `crates/aidp-agents/src/models/user_message.rs` | SUPERSEDED | `aidp-agents/src/models/agent_handle.rs`, `agent_image.rs`, `agent_answer.rs`, `rate_limit_window.rs`, `rate_window_signal.rs`, `enums/agent_event.rs` | THEIRS models a send_prompt/turn contract; OURS keeps the AgentControl handle and AgentEvent stream |
| M | `crates/aidp-agents/src/provider.rs` | SUPERSEDED | same path, feature part only | stage 1 (aliases): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `crates/aidp-agents/src/resolve.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-agents/src/routing.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-agents/tests/fixtures/providers_config_claude_alias.json` | PORTED | same path (adapted) | stage 1 (aliases) |
| A | `crates/aidp-agents/tests/fixtures/providers_config_gemini.json` | PORTED | same path (adapted) | stage 2 (Gemini) |
| A | `crates/aidp-agents/tests/fixtures/routing/config.json` | PORTED | same path (adapted) | stage 3 (routing) |
| M | `crates/aidp-agents/tests/unit/agent_handle_tests.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-agents/tests/unit/config_tests.rs` | SUPERSEDED | same path, feature part only | stage 1 (aliases): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| A | `crates/aidp-agents/tests/unit/gemini_approval_mode_tests.rs` | PORTED | `aidp-provider-gemini/tests/unit/gemini_approval_mode_tests.rs` | stage 2 |
| A | `crates/aidp-agents/tests/unit/provider_tests.rs` | SUPERSEDED | `aidp-agents/tests/unit/agent_handle_tests.rs`, `aidp-provider-*/tests/unit/*_provider_tests.rs` | THEIRS tests the trait defaults of its provider contract; OURS tests each provider and the handle |
| A | `crates/aidp-agents/tests/unit/routing_tests.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| M | `crates/aidp-cli/src/args.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| M | `crates/aidp-cli/src/args/gateway.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| M | `crates/aidp-cli/src/commands/agents.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| M | `crates/aidp-cli/src/commands/doctor.rs` | SUPERSEDED | same path, feature part only | stage 1 (aliases): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `crates/aidp-cli/src/commands/gateway.rs` | PORTED | same path (identical to THEIRS) | stage 1 (aliases) |
| M | `crates/aidp-cli/src/commands/memory_hook.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-cli/src/models/constants/agent_delegation.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| M | `crates/aidp-cli/src/models/constants/mod.rs` | PORTED | same path (identical to THEIRS) | stage 1 (aliases) |
| A | `crates/aidp-cli/src/models/delegated_launch.rs` | SUPERSEDED | `aidp-cli/src/commands/agents.rs` (`aidp agents run` starts the provider through `AgentProvider::start`) | stage 1; no command-line struct per runner |
| M | `crates/aidp-cli/src/models/enums/mod.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-cli/src/models/enums/route_kind_arg.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| M | `crates/aidp-cli/src/models/mod.rs` | SUPERSEDED | `aidp-cli/src/commands/agents.rs` | THEIRS registers `delegated_launch`, which OURS does not have |
| A | `crates/aidp-cli/tests/fixtures/agent_delegation/providers.json` | PORTED | same path (adapted) | stage 1 (aliases) |
| A | `crates/aidp-cli/tests/fixtures/agent_delegation/worker.md` | PORTED | same path (identical to THEIRS) | stage 1 (aliases) |
| A | `crates/aidp-cli/tests/fixtures/agent_routing/config.json` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-cli/tests/fixtures/pipeline_auto_provider.yaml` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| M | `crates/aidp-cli/tests/snapshots/integration__cli_surface__agents_help.snap` | PORTED | same path (identical to THEIRS) | stage 1 (aliases) |
| A | `crates/aidp-cli/tests/unit/agents_delegation_tests.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| A | `crates/aidp-cli/tests/unit/agents_routing_tests.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| M | `crates/aidp-cli/tests/unit/doctor_providers_tests.rs` | SUPERSEDED | same path, feature part only | stage 1 (aliases): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `crates/aidp-cli/tests/unit/validate_providers_tests.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-gateway/src/agent_process_runner.rs` | SUPERSEDED | `aidp-provider-claude/src/claude_runner.rs` (`ClaudeProcessRunner`) behind `builtin_providers::production_runner` | process spawning stays in the provider crate |
| A | `crates/aidp-gateway/src/claude_events.rs` | SUPERSEDED | `aidp-provider-claude/src/claude_stream.rs`, `models/claude_stream_normalizer.rs`, `models/user_stream_message.rs` | Claude stream translation lives in the provider crate |
| A | `crates/aidp-gateway/src/claude_input.rs` | SUPERSEDED | `aidp-provider-claude/src/claude_stream.rs`, `models/claude_stream_normalizer.rs`, `models/user_stream_message.rs` | Claude stream translation lives in the provider crate |
| M | `crates/aidp-gateway/src/claude_provider.rs` | SUPERSEDED | `aidp-provider-claude/src/claude_provider.rs` | provider crate |
| D | `crates/aidp-gateway/src/claude_runner.rs` | PORTED | removed from the gateway as in THEIRS; the content lives in `aidp-provider-claude` | deletion matches: the file is absent on OURS |
| M | `crates/aidp-gateway/src/cli_api.rs` | PORTED | same path (identical to THEIRS) | stage 1 (aliases) |
| M | `crates/aidp-gateway/src/client.rs` | PORTED | same path (identical to THEIRS) | stage 1 (aliases) |
| A | `crates/aidp-gateway/src/gemini_events.rs` | PORTED | `aidp-provider-gemini/src/gemini_events.rs`, `gemini_provider.rs` | stage 2, in the provider crate instead of the gateway |
| A | `crates/aidp-gateway/src/gemini_provider.rs` | PORTED | `aidp-provider-gemini/src/gemini_events.rs`, `gemini_provider.rs` | stage 2, in the provider crate instead of the gateway |
| M | `crates/aidp-gateway/src/health.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| M | `crates/aidp-gateway/src/http.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-gateway/src/launch_policy.rs` | SUPERSEDED | `aidp-agents/src/models/agent_spec.rs` (`validate_spec`) and each provider `validate_spec`; `aidp-gateway/src/models/constants/launch_policy.rs` | the shared policy check is part of the provider contract |
| M | `crates/aidp-gateway/src/lib.rs` | SUPERSEDED | same path, feature part only | stage 3 (routing): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `crates/aidp-gateway/src/mcp_provider.rs` | SUPERSEDED | `aidp-provider-claude/src/mcp_provider.rs` | provider crate |
| A | `crates/aidp-gateway/src/models/answered_questions.rs` | SUPERSEDED | `aidp-provider-claude/src/models/` (`claude_code_provider`, `content_block`, `control_response_*`, `tool_result_block`, `question_answers_input`) | Claude wire models live in the provider crate |
| M | `crates/aidp-gateway/src/models/claude_code_provider.rs` | SUPERSEDED | `aidp-provider-claude/src/models/` (`claude_code_provider`, `content_block`, `control_response_*`, `tool_result_block`, `question_answers_input`) | Claude wire models live in the provider crate |
| D | `crates/aidp-gateway/src/models/claude_launch.rs` | PORTED | removed from the gateway as in THEIRS; the content lives in `aidp-provider-claude` | deletion matches: the file is absent on OURS |
| A | `crates/aidp-gateway/src/models/constants/claude_stream.rs` | SUPERSEDED | `aidp-provider-claude/src/models/constants/claude_stream.rs` | provider crate |
| A | `crates/aidp-gateway/src/models/constants/gemini.rs` | PORTED | `aidp-provider-gemini/src/models/constants/gemini_*.rs` | stage 2 |
| A | `crates/aidp-gateway/src/models/constants/host_auth.rs` | SUPERSEDED | `aidp-provider-claude/src/models/constants/claude_credentials.rs` | host credential variables dropped for an alias in the Claude provider |
| M | `crates/aidp-gateway/src/models/constants/mod.rs` | SUPERSEDED | same path, feature part only | stage 3 (routing): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `crates/aidp-gateway/src/models/constants/process.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-gateway/src/models/constants/provider_settings.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/constants/routing.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| M | `crates/aidp-gateway/src/models/constants/session_context.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/src/models/constants/session_events.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-gateway/src/models/constants/session_follow_up.rs` | PORTED | `aidp-provider-gemini/src/models/constants/gemini_messages.rs` | stage 2: the follow-up refusals are the provider's |
| M | `crates/aidp-gateway/src/models/content_block.rs` | SUPERSEDED | `aidp-provider-claude/src/models/` (`claude_code_provider`, `content_block`, `control_response_*`, `tool_result_block`, `question_answers_input`) | Claude wire models live in the provider crate |
| A | `crates/aidp-gateway/src/models/control_request_body.rs` | SUPERSEDED | `aidp-provider-claude/src/models/` (`claude_code_provider`, `content_block`, `control_response_*`, `tool_result_block`, `question_answers_input`) | Claude wire models live in the provider crate |
| A | `crates/aidp-gateway/src/models/control_request_line.rs` | SUPERSEDED | `aidp-provider-claude/src/models/` (`claude_code_provider`, `content_block`, `control_response_*`, `tool_result_block`, `question_answers_input`) | Claude wire models live in the provider crate |
| M | `crates/aidp-gateway/src/models/enums/content_block_type.rs` | SUPERSEDED | `aidp-provider-claude/src/models/enums/` | Claude wire enums live in the provider crate |
| M | `crates/aidp-gateway/src/models/enums/control_subtype.rs` | SUPERSEDED | `aidp-provider-claude/src/models/enums/` | Claude wire enums live in the provider crate |
| A | `crates/aidp-gateway/src/models/enums/gemini_event.rs` | PORTED | `aidp-provider-gemini/src/models/enums/` | stage 2 |
| A | `crates/aidp-gateway/src/models/enums/gemini_role.rs` | PORTED | `aidp-provider-gemini/src/models/enums/` | stage 2 |
| A | `crates/aidp-gateway/src/models/enums/gemini_severity.rs` | PORTED | `aidp-provider-gemini/src/models/enums/` | stage 2 |
| A | `crates/aidp-gateway/src/models/enums/gemini_status.rs` | PORTED | `aidp-provider-gemini/src/models/enums/` | stage 2 |
| M | `crates/aidp-gateway/src/models/enums/image_media_type.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/src/models/enums/mod.rs` | SUPERSEDED | same path, feature part only | stage 3 (routing): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| A | `crates/aidp-gateway/src/models/enums/provider_settings_failure.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/enums/routing_event.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| M | `crates/aidp-gateway/src/models/enums/session_profile.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/src/models/enums/stream_message_type.rs` | SUPERSEDED | `aidp-provider-claude/src/models/enums/` | Claude wire enums live in the provider crate |
| A | `crates/aidp-gateway/src/models/follow_up.rs` | SUPERSEDED | `aidp-provider-gemini/src/gemini_turns.rs`, `models/gemini_turn_state.rs` | OURS continues a Gemini conversation inside the provider handle, the gateway keeps no follow-up struct |
| M | `crates/aidp-gateway/src/models/gateway_capabilities.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/gemini_control.rs` | PORTED | `aidp-provider-gemini/src/models/` | stage 2 |
| A | `crates/aidp-gateway/src/models/gemini_error.rs` | PORTED | `aidp-provider-gemini/src/models/` | stage 2 |
| A | `crates/aidp-gateway/src/models/gemini_provider.rs` | PORTED | `aidp-provider-gemini/src/models/` | stage 2 |
| A | `crates/aidp-gateway/src/models/gemini_stats.rs` | PORTED | `aidp-provider-gemini/src/models/` | stage 2 |
| A | `crates/aidp-gateway/src/models/gemini_translator.rs` | PORTED | `aidp-provider-gemini/src/models/` | stage 2 |
| M | `crates/aidp-gateway/src/models/mod.rs` | SUPERSEDED | same path, feature part only | stage 3 (routing): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| A | `crates/aidp-gateway/src/models/provider_build.rs` | SUPERSEDED | `aidp-gateway/src/builtin_providers.rs` (a match on `ProviderRunner`) and `ProvidersConfig::validate` | no runtime registry of runners: the runner set is the `ProviderRunner` enum |
| A | `crates/aidp-gateway/src/models/provider_cooldowns.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-gateway/src/models/provider_env_input.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/provider_env_view.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| M | `crates/aidp-gateway/src/models/provider_health.rs` | SUPERSEDED | same path, feature part only | stage 4 (settings, cards, skill): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| A | `crates/aidp-gateway/src/models/provider_input.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/provider_settings_error_body.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/provider_settings_request.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/provider_settings_view.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/provider_view.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/route_preview_request.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/routing_decision_record.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-gateway/src/models/routing_input.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/routing_outcome_record.rs` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-gateway/src/models/routing_state.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-gateway/src/models/routing_view.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/rule_input.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/models/runner_registration.rs` | SUPERSEDED | `aidp-gateway/src/builtin_providers.rs` (a match on `ProviderRunner`) and `ProvidersConfig::validate` | no runtime registry of runners: the runner set is the `ProviderRunner` enum |
| A | `crates/aidp-gateway/src/models/runner_registry.rs` | SUPERSEDED | `aidp-gateway/src/builtin_providers.rs` (a match on `ProviderRunner`) and `ProvidersConfig::validate` | no runtime registry of runners: the runner set is the `ProviderRunner` enum |
| A | `crates/aidp-gateway/src/models/settings_changed_event.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| D | `crates/aidp-gateway/src/models/stdin_guard.rs` | PORTED | removed from the gateway as in THEIRS; the content lives in `aidp-provider-claude` | deletion matches: the file is absent on OURS |
| A | `crates/aidp-gateway/src/models/tool_result_block.rs` | SUPERSEDED | `aidp-provider-claude/src/models/` (`claude_code_provider`, `content_block`, `control_response_*`, `tool_result_block`, `question_answers_input`) | Claude wire models live in the provider crate |
| M | `crates/aidp-gateway/src/native_runs/dispatch.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-gateway/src/provider_config_file.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/provider_registry.rs` | SUPERSEDED | `aidp-gateway/src/builtin_providers.rs` (a match on `ProviderRunner`) and `ProvidersConfig::validate` | no runtime registry of runners: the runner set is the `ProviderRunner` enum |
| A | `crates/aidp-gateway/src/provider_settings.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/src/provider_settings_input.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| M | `crates/aidp-gateway/src/remote_sessions.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-gateway/src/routing.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| M | `crates/aidp-gateway/src/session_context.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/src/sessions.rs` | SUPERSEDED | same path, feature part only | stage 1 (aliases): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `crates/aidp-gateway/src/settings_routes.rs` | SUPERSEDED | same path, feature part only | stage 4 (settings, cards, skill): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| A | `crates/aidp-gateway/tests/common_claude/mod.rs` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| M | `crates/aidp-gateway/tests/common_native/fake_provider.rs` | SUPERSEDED | same path, feature part only | stage 3 (routing): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| A | `crates/aidp-gateway/tests/common_scripted/held_runner.rs` | SUPERSEDED | `aidp-gateway/tests/unit/sessions_tests.rs` (`HeldRunner`, `held_manager`), `common_scripted/scripted_runner.rs` | test helpers of THEIRS session tests |
| M | `crates/aidp-gateway/tests/common_scripted/mod.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/tests/common_scripted/scripted_child.rs` | PORTED | same path (adapted) | stage 2 (Gemini) |
| M | `crates/aidp-gateway/tests/common_scripted/scripted_runner.rs` | SUPERSEDED | same path, feature part only | stage 2 (Gemini): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| A | `crates/aidp-gateway/tests/common_scripted/session_stack.rs` | SUPERSEDED | `aidp-gateway/tests/unit/sessions_tests.rs` (`HeldRunner`, `held_manager`), `common_scripted/scripted_runner.rs` | test helpers of THEIRS session tests |
| A | `crates/aidp-gateway/tests/fixtures/claude_events/lines.json` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/gemini/follow_up.jsonl` | DROPPED | covered by `aidp-provider-gemini/tests/unit/gemini_turns_tests.rs` and `gemini_events_tests.rs`, which build these streams inline | fixtures of THEIRS gateway-side translator; no test of OURS reads them |
| A | `crates/aidp-gateway/tests/fixtures/gemini/init_only.jsonl` | DROPPED | covered by `aidp-provider-gemini/tests/unit/gemini_turns_tests.rs` and `gemini_events_tests.rs`, which build these streams inline | fixtures of THEIRS gateway-side translator; no test of OURS reads them |
| A | `crates/aidp-gateway/tests/fixtures/gemini/no_init.jsonl` | DROPPED | covered by `aidp-provider-gemini/tests/unit/gemini_turns_tests.rs` and `gemini_events_tests.rs`, which build these streams inline | fixtures of THEIRS gateway-side translator; no test of OURS reads them |
| A | `crates/aidp-gateway/tests/fixtures/gemini/result_error.jsonl` | PORTED | `aidp-provider-gemini/tests/fixtures/gemini/` | stage 2 |
| A | `crates/aidp-gateway/tests/fixtures/gemini/success.jsonl` | PORTED | `aidp-provider-gemini/tests/fixtures/gemini/` | stage 2 |
| A | `crates/aidp-gateway/tests/fixtures/gemini/tool_error.jsonl` | PORTED | `aidp-provider-gemini/tests/fixtures/gemini/` | stage 2 |
| A | `crates/aidp-gateway/tests/fixtures/gemini_provider/providers.json` | PORTED | same path (identical to THEIRS) | stage 2 (Gemini) |
| A | `crates/aidp-gateway/tests/fixtures/gemini_provider/providers_unenforced.json` | PORTED | same path (adapted) | stage 2 (Gemini) |
| A | `crates/aidp-gateway/tests/fixtures/provider_alias/providers.json` | PORTED | same path (adapted) | stage 1 (aliases) |
| A | `crates/aidp-gateway/tests/fixtures/provider_registry/new_runner.json` | SUPERSEDED | `aidp-gateway/tests/provider_alias_launch.rs`, `gemini_provider_launch.rs`, `aidp-agents/tests/unit/config_tests.rs` | tests of the THEIRS registry; OURS tests the launch of each runner and the config validation |
| A | `crates/aidp-gateway/tests/fixtures/provider_registry/providers.json` | SUPERSEDED | `aidp-gateway/tests/provider_alias_launch.rs`, `gemini_provider_launch.rs`, `aidp-agents/tests/unit/config_tests.rs` | tests of the THEIRS registry; OURS tests the launch of each runner and the config validation |
| A | `crates/aidp-gateway/tests/fixtures/provider_settings/cooldowns.json` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/fixtures/provider_settings/current.json` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/fixtures/provider_settings/existing_config.json` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/fixtures/provider_settings/request_first.json` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/fixtures/provider_settings/request_invalid.json` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/fixtures/provider_settings/request_unenforced.json` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/fixtures/provider_settings/request_unenforced_invalid.json` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/fixtures/provider_settings/request_valid.json` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/fixtures/routing/auto_stage.yaml` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-gateway/tests/fixtures/routing/config.json` | PORTED | same path (identical to THEIRS) | stage 3 (routing) |
| A | `crates/aidp-gateway/tests/fixtures/routing/native_config.json` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-gateway/tests/fixtures/session_ids/claude_record.json` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_ids/gemini_record.json` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_ids/unprovidered_record.json` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_input/ask_tool_use.jsonl` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_input/ask_with_request.jsonl` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_input/init.jsonl` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_pipeline/auth_failure.jsonl` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_pipeline/expected.json` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_pipeline/failing.jsonl` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_pipeline/rich.jsonl` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/fixtures/session_pipeline/unparsed.jsonl` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/gemini_provider_launch.rs` | PORTED | same path (adapted) | stage 2 (Gemini) |
| M | `crates/aidp-gateway/tests/integration.rs` | SUPERSEDED | same path, feature part only | stage 1 (aliases): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `crates/aidp-gateway/tests/mcp_resume.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/tests/native_launch_paths.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| M | `crates/aidp-gateway/tests/native_runs.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-gateway/tests/provider_alias_launch.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| A | `crates/aidp-gateway/tests/provider_registry_launch.rs` | SUPERSEDED | `aidp-gateway/tests/provider_alias_launch.rs`, `gemini_provider_launch.rs`, `aidp-agents/tests/unit/config_tests.rs` | tests of the THEIRS registry; OURS tests the launch of each runner and the config validation |
| A | `crates/aidp-gateway/tests/provider_settings_http.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/routing_launch.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-gateway/tests/routing_native_fallback.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| A | `crates/aidp-gateway/tests/session_follow_up.rs` | SUPERSEDED | `aidp-gateway/tests/gemini_provider_launch.rs` (`an_interactive_session_continues_through_the_provider_session_id`), `aidp-provider-gemini/tests/unit/gemini_turns_tests.rs` | stage 2 |
| A | `crates/aidp-gateway/tests/session_input.rs` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/session_pipeline_characterization.rs` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/unit/agent_process_runner_tests.rs` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/unit/claude_command_tests.rs` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/unit/claude_events_tests.rs` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/unit/claude_input_tests.rs` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| A | `crates/aidp-gateway/tests/unit/claude_launch_args_tests.rs` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_stream_tests.rs`, `claude_runner_tests.rs`, `aidp-gateway/tests/unit/claude_argv_golden_tests.rs`, `claude_stdin_tests.rs` | characterization of THEIRS' gateway-side Claude translation; OURS characterizes the same wire in the provider crate and keeps its argv and stdin goldens |
| M | `crates/aidp-gateway/tests/unit/claude_permissions_tests.rs` | SUPERSEDED | `aidp-provider-claude/tests/unit/claude_permissions_tests.rs` | provider crate |
| M | `crates/aidp-gateway/tests/unit/client_tests.rs` | PORTED | same path (adapted) | stage 1 (aliases) |
| M | `crates/aidp-gateway/tests/unit/gateway_capabilities_tests.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/unit/gemini_events_tests.rs` | PORTED | `aidp-provider-gemini/tests/unit/gemini_events_tests.rs`, `gemini_provider_tests.rs` | stage 2 |
| A | `crates/aidp-gateway/tests/unit/gemini_provider_tests.rs` | PORTED | `aidp-provider-gemini/tests/unit/gemini_events_tests.rs`, `gemini_provider_tests.rs` | stage 2 |
| M | `crates/aidp-gateway/tests/unit/health_tests.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/tests/unit/hosted_permissions_tests.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| A | `crates/aidp-gateway/tests/unit/provider_config_file_tests.rs` | PORTED | same path (identical to THEIRS) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/unit/provider_registry_tests.rs` | SUPERSEDED | `aidp-gateway/tests/provider_alias_launch.rs`, `gemini_provider_launch.rs`, `aidp-agents/tests/unit/config_tests.rs` | tests of the THEIRS registry; OURS tests the launch of each runner and the config validation |
| A | `crates/aidp-gateway/tests/unit/provider_settings_input_tests.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/unit/provider_settings_tests.rs` | PORTED | same path (adapted) | stage 4 (settings, cards, skill) |
| A | `crates/aidp-gateway/tests/unit/routing_tests.rs` | PORTED | same path (adapted) | stage 3 (routing) |
| M | `crates/aidp-gateway/tests/unit/session_context_tests.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/tests/unit/session_fake_provider_tests.rs` | SUPERSEDED | same path, feature part only | stage 3 (routing): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `crates/aidp-gateway/tests/unit/session_profile_tests.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/tests/unit/session_shutdown_tests.rs` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `crates/aidp-gateway/tests/unit/sessions_tests.rs` | SUPERSEDED | same path, feature part only | stage 4 (settings, cards, skill): the feature hunks are in; the rest of the diff is THEIRS' provider-contract refactor (send_prompt, turn and quota types, gateway-side Claude translation), which OURS replaces with its AgentControl and provider crates |
| M | `aidp/docs/development.md` | SUPERSEDED | same path | OURS changed it earlier (provider-agnostic gateway work before the port) |
| M | `aidp/docs/gateway-api.md` | PORTED | same path (adapted) | stage 1 (aliases) |
| M | `aidp/docs/providers.md` | PORTED | same path (adapted) | stage 1 (aliases) |
