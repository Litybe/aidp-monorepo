# Driver: `paused` details (reviewers, loops, plan tasks, downgrades)

Moved from `SKILL.md` step 6, `paused` branch. The first part of the branch (record-resume, transport_error, malformed_envelope, relaying questions) stays in `SKILL.md`.

     **No reviewer ever pauses on `needs_review`** — the emitter marks every `agent: reviewer` stage
     soft, and `agents/reviewer.md` requires `completed` + `signals.has_blocking_findings` for findings.
     So a paused reviewer means `blocked`/`failed`/questions: the review could not be *produced*, not
     that the code has problems. `at: "<loop name>"` means the correction loop **exhausted its
     iterations** with blocking findings still open; the envelope is that reviewer's. A loop body must
     end with a stage re-declaring the output its `when:` reads (for convergence detection), which
     `templates/legacy/dev-aidp.yaml` does like `dev-studio` (archived); a reviewer stage feeding
     a correction loop no longer hard-pauses on a skipped control alone.
     
     **Authoring `type: loop` templates:** A correction loop's body MUST end with a stage that 
     re-declares the output its `when:` clause reads — conventionally `rereview` with `agent: reviewer` 
     and `outputs: [findings.json, summary.md]`. Without it, the loop cannot converge: the condition 
     never changes and the review stage is not linked back for the emitter to track. `dev-aidp` (archived) and
     `dev-studio` (archived) follow this pattern; see docs/agents-reference.md 
     for the full field-level contract.
     
     **Nor does a single plan task** — a task deferring shared-file work to `follow_ups`, or flagging a
     concern with `needs_review`, is normal (§ Plan-driven stages below); the merge sub-agent sees every
     task's full envelope and decides whether the *stage* still needs a human. Only `blocked`/`failed`/
     `ask_user_questions` pause at `<stage>#<task_id>`; an unreconciled `needs_review` instead shows up
     one step later, on the merge dispatch's own envelope at `<stage>`.
     **Nor does a skills downgrade.** An executor that did not load its declared skills keeps its reply,
     capped at `needs_review` with `signals.skills_not_loaded`; the run continues, reconcile records the
     list per stage and `aidp run summary` prints it as a warning. Read-only roles still fail after one retry.
     **Nor does a stage a correction loop repairs.** Examples: `implement` in `dev-aidp` (archived) (the stage
     the review axes read), `verify` in `dev-studio` (archived), and the in-loop `refix`. When such a stage replies
     `needs_review` (red tests it could not fix, even ones that also fail on the default branch), the run
     continues. The review receives the report and files it as a blocking finding, and the first
     correction loop iteration fixes it. The emitted `__REVIEWED` set lists these stages. If the loop
     cannot fix it, the run pauses at `at: "<loop name>"`.
     ⚠️ This pause is **not a gate**: no `approved_gates` value reopens it, and resuming replays the
     cached envelope and pauses at the same place. Fix the cause, don't try to approve past it.
   A `paused` at `<stage>#<task_id>` is a **plan task** that is blocked/failed or asked for a human —
   never one that merely returned `needs_review` (see above) — and the stage's other tasks may well have
   succeeded; `aidp workflow plan-status` / `aidp run state` show which.
