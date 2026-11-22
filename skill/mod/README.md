# aidp-mod

A Claude Code mod with two modules, loaded through `hooks/index.js` (hooks.json takes a single module path).

- `condense.js`: after a Bash call, output over 4000 chars is replaced by the error/warning lines (+-2 lines of context), the first 20 and last 40 lines, with `[... N lines omitted ...]` markers. The full output is saved under the session scratchpad (`aidp-mod/*.log`) and the path is the last line. Failed calls are condensed the same way. Non-Bash tools pass through untouched.
- `route.js`: sticky Haiku routing of read-only subagents via `turn.step`, with a usage JSONL log.

## Dev load

    claude --plugin-dir skill/mod

Needs Claude Code 2.1.287+ (2.1.326+ for `$.session.info`). Tests: `node --test skill/mod/test/condense.test.js`.

## Env vars

| Var | Effect |
| --- | --- |
| `AIDP_MOD_CONDENSE=0` | disable condense |
| `AIDP_MOD_CONDENSE_MAX` | char threshold, default 4000 |
| `AIDP_MOD_ROUTE=0` | disable routing |

## Warning

Mods are not sandboxed: they run with your session's file, process and network access. Read the code before loading.
