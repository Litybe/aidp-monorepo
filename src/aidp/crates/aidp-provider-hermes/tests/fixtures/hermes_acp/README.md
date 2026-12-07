Real `hermes acp` captures (Hermes Agent 0.23.5, model `anthropic:claude-haiku-5-5`), one JSON-RPC frame per line as `{"dir": "in"|"out", "frame": ...}`: `out` is what the client sent, `in` what Hermes sent. Paths are rewritten to `C:/work` and `C:/home`, the model list is cut to the current model.

| File | Scenario |
|---|---|
| `tool_call.jsonl` | initialize, session/new, model and effort set, one prompt with a `read_file` tool call |
| `interrupt.jsonl` | a long prompt cancelled with `session/cancel` (`stopReason: cancelled`), text chunks cut to 12 |
| `resume.jsonl` | a new process, `session/load` (history replayed before the reply), one prompt |
| `resume_oneshot.jsonl` | `session/load` of a session created by `hermes chat --oneshot` |
| `permission.jsonl` | edit approval policy `ask`: a `session/request_permission` answered `allow_once`, a failed terminal tool |
| `background_delegation.jsonl` | `delegate_task` in background: its result arrives as a turn with no prompt in flight |
| `error.jsonl` | `session/load` of an unknown id (JSON-RPC error `not_found`), an unknown model that silently falls back |
