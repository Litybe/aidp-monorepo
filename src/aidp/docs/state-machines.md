# State machines

Every lifecycle of the daemon is a pure machine behind one contract, `aidp_fsm::Machine`
(`crates/aidp-fsm`): `advance(state, event) -> Result<(state, effects), reject>`. A machine does no I/O.
Its caller loads the state, calls `advance`, stores the new state (and its journal row) in one
transaction, then runs the effects. A refused event changes nothing.

| Entity | Machine | States | Events | Applied by | Journal | Persistence |
|---|---|---|---|---|---|---|
| Session | `SessionMachine` (`aidp-gateway-sessions/src/session_machine.rs`) | `queued`, `starting`, `running`, `waiting_user`, `cancelling`, `done`, `failed`, `cancelled`, `orphaned`, `idle`; flag `resumed` | `Launch`, `Started`, `QuestionAsked`, `QuestionAnswered`, `Exited`, `Cancel`, `LaunchFailed`, `DaemonRestarted`, `TurnCompleted`, `TurnEnded`, `MessageSent`, `Relaunched` | `SessionManager` (`sessions.rs`) | `transitions`, kind `1` | `sessions` row, launch data in `session_cold` |
| Native run | `NativeRunMachine` (`native_run_machine.rs`) | `pending`, `running`, `waiting_gate`, `paused`, `done`, `failed`, `cancelled` | `Started`, `Resumed`, `GateReached`, `GateApproved`, `Halted`, `Finished`, `Failed`, `Cancelled` | `RunStore::transition` (`native_runs/state.rs`) | `transitions`, kind `2` | `runs` row, view in `runs.native` |
| Native stage row | `NativeStageMachine` (`native_stage_machine.rs`) | `pending`, `running`, `done`, `failed`, `skipped`, `cancelled`; flag `resumed` | `Began`, `Settled`, `Failed`, `Cancelled`, `Skipped`, `Completed`, `Reset`, `DaemonRestarted` | stage helpers of `RunStore` | `transitions`, kind `3` | rows of `runs.native` |
| Agent job | `AgentJobMachine` (`agent_job_machine.rs`) | `pending`, `claimed`, `done`, `consumed`, `cancelled`; counters `claims`, `resumed` | `Claimed`, `LeaseExpired`, `HostTimedOut`, `NoHost`, `Delivered`, `CancelRequested`, `Consumed` | `AgentBoard` (`native_runs/agent_board.rs`) | none | `<run_dir>/agent-jobs/<seq>.json` |
| Flow run | `FlowMachine` (`aidp-flows/src/machine.rs`; `advance(def, state, event)` is the same function with the definition apart) | `running`, `paused`, `pausing`, `waiting_human`, `waiting_external`, `done`, `failed`, `escalated`, `aborted`, plus the status of each step | `Start`, `ActionFinished`, `PipelineFinished`, `PipelineOrphaned`, `BudgetInsufficient`, `ResourceBusy`, `TicketBudgetExceeded`, `AgentQuestion`, `AgentAnswered`, `HumanDecision`, `WaitSatisfied`, `Pause`, `Resume`, `Abort`, `Retry`, `Skip`, `MarkPassed`, `Manual` | `Executor::deliver_locked` (`flows/executor.rs`) | `flow_journal`, text lines written by the machine's `Journal` effects | `flows` row (hot state, runtime), `flow_cold` (definition, ticket snapshot) |
| Ticket | `TicketMachine` (`aidp-tickets/src/ticket_machine.rs`), an adapter over `guard_with_reason` | `todo`, `queued`, `in-progress`, `in-review`, `done`, `blocked`, `cancelled` | a `TicketMove`: target status, actor, `force`, adoption reason | the sites below, each through `guard` | `ticket_events` (`ledger::append`) | `tickets` row |

## Session restart

`DaemonRestarted { resumable }` on a live session that was not resumed moves it to `queued` with `resumed`
set when `resumable` is true; a second time, or `resumable: false`, it ends `orphaned`. `SessionManager`
feeds `resumable: true` only from a clean stop, once the stop itself killed the agent and saw it exit, and only for a free-standing
session (`SessionRecord::is_free_standing`, `session_resume.rs`); the boot pass always feeds `false`. The
`resumed` flag is stored on the record and survives restarts; `TurnCompleted`, fed after the first turn that
completed without error since a relaunch, clears it, so a session that ran again can be relaunched at a later stop. Details: [gateway-api.md](gateway-api.md#restart-and-automatic-resume).

## Session relaunch

`Relaunched` is the only event an ended session accepts: it goes back to `queued` with `resumed` set and starts again under its own id.
Only `SessionManager::relaunch` feeds it, on a user's request. Details: [gateway-api.md](gateway-api.md#relaunch-under-the-same-id).

## Ticket status writes

The ticket machine is not driven by one caller: every site calls `guard` (or `guard_with_reason`)
and writes the status itself. `lifecycle.rs` runs `guard` as a backstop on each `on_*` transition.
`ticket.status` is the bus event of a move.

| Site | Guard | Ledger | `ticket.status` |
|---|---|---|---|
| `lifecycle.rs` `on_started`, `on_ended`, `on_gate`, `on_gate_answered`, `on_pr_state` | yes | by the dispatcher caller | by the dispatcher caller, except `on_started` (publishes `ticket.started`) |
| `lifecycle.rs` `adopt` | yes, with the adoption reason | yes | yes |
| `dispatcher.rs` queue move before a launch | yes | yes | yes |
| `dispatcher.rs` requeue after a queue race | yes | yes | yes |
| `dispatcher.rs` flow start (`record_flow_started`) | yes, as `flow` | yes | yes |
| `dispatcher.rs` gate timeout | yes | yes | yes |
| `flows/executor.rs` status sync of a run | yes, as `flow` | yes | yes |
| `http.rs` status change, manual start, `pr_actions.rs` merge | yes, as `human` | yes | yes, except the manual start |
| `ticket_force.rs` forced move | no, by design: any column | yes | yes |
| `aidp-tickets/src/cli.rs` verbs, `github_sync.rs` | yes | yes | no: another process, no bus |

## Rules

- A new lifecycle is a type implementing `Machine`, in its own file, with its transition table in the
  docs of its feature and its tests in `tests/unit/`.
- A machine returns effects; it never performs them. Journal codes of `transitions` are integers and
  are never renumbered.
- A move that leaves the state as it is is applied but not journaled (sessions, native runs and rows).
- The quota relaunch of an `auto` stage adds no transition to any machine: the stage row stays `running` and the new session is another attempt.
- The details of each machine: [native-execution.md](native-execution.md) (runs, rows, agent jobs),
  [gateway-api.md](gateway-api.md) (sessions), [flows.md](flows.md) (flow runs),
  [tickets.md](tickets.md) (ticket statuses).
