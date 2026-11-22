# Driver: execution plan and native execution

## Execution plan

Workflow mode is unchanged: you still run `aidp workflow emit` and the `Workflow` tool exactly as above. Internally, `aidp` first compiles the pass into a typed execution plan, and `workflow.js` is a rendering of it. To inspect the plan for a run, call `aidp run plan-exec --run <run_id>`: it writes `<run_dir>/execution-plan.json` and prints the path. The plan covers the current pass only and is recomputed on every call. See `docs/native-execution.md`.

## Native execution

The daemon can also run a pipeline itself, with no Workflow session: `aidp run exec <template> --target <id> --inputs-file <path> [--foreground]`, or `POST /api/runs`. The driver protocol above applies to Workflow runs only and is unchanged. See `docs/native-execution.md`.

A native run carries an immutable `autonomous` flag. In an autonomous run every gate is pre-approved, agents never ask and record their choices as `assumptions`, and a stage blocked twice fails with reason `blocked-twice`. This does not change the driver protocol. See the Autonomy section of `docs/native-execution.md`.

### Which mode for which launch

| Launch | Mode | Autonomous by default |
|---|---|---|
| `/run-pipeline-v7`, `aidp workflow emit` | workflow | no |
| `aidp run exec`, `POST /api/runs` | native | per request |
| Viewer launch, `aidp gateway start --template` | native | no (viewer: user chooses) |
| Ticket dispatcher and Start, flow `pipeline` step | native | yes |
| Presets and automations | native | opt-in with `autonomous: true` |

`engine: "workflow"` (legacy alias `v7`) on a daemon launch, preset or automation restores the Claude-session-driven `workflow.js` path. This skill itself always drives workflow mode. See `docs/native-execution.md`.
