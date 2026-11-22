# aidp-mod

A Claude Code mod with two modules, loaded through `hooks/index.js` (hooks.json takes a single module path).

- `condense.js`: after a Bash call, output over 4000 chars is replaced by the error/warning lines (+-2 lines of context), the first 20 and last 40 lines, with `[... N lines omitted ...]` markers. The full output is saved in the journal directory (`<dir>/<timestamp>-<id>.log`) and the path is the last line. Failed calls are condensed the same way. Non-Bash tools pass through untouched.
- `usage.js`: logs the token counters of every model step. It never changes the step.

Needs Claude Code 2.1.326+. Tests: `node --test skill/mod/test/*.test.js`.

## Env vars

| Var | Effect |
| --- | --- |
| `AIDP_MOD_CONDENSE=0` | disable condense |
| `AIDP_MOD_CONDENSE_MAX` | char threshold, default 4000 |
| `AIDP_MOD_USAGE_LOG` | journal directory (default: see below) |

## Journal

Directory: `AIDP_MOD_USAGE_LOG`, else `<scratchpadDir>/aidp-mod`, else `<TEMP>/aidp-mod`, else `<TMPDIR>/aidp-mod`, else nothing is logged (nor saved by condense).

One file per session and module load: `<sessionId>-<startTimestamp>.jsonl`. Every line has `ts`, `kind`, `sessionId`, `cwd`, `run` (`AIDP_RUN` or null), `stage` (`AIDP_STAGE` or null), plus:

- `usage`: `agentId`, `agentType`, `model` (asked), `servedModel`, `input_tokens`, `output_tokens`, `cache_read_input_tokens`, `cache_creation_input_tokens`.
- `condense`: `bytesBefore`, `bytesAfter`, `command` (first 80 chars), `rawPath`.

## Load

Dev, one session: `claude --plugin-dir skill/mod`.

In aidp stage sessions, either:

- No install: set `CLAUDE_CODE_PLUGIN_DIRS=<repo>/skill/mod` in the environment of the aidp gateway daemon. The gateway passes its whole environment to the `claude -p` child.
- From the marketplace in this repo (`.claude-plugin/marketplace.json`):

      claude plugin marketplace add <owner>/<repo>
      claude plugin install aidp-mod@aidp

## Warning

Mods are not sandboxed: they run with your session's file, process and network access. Read the code before loading.
