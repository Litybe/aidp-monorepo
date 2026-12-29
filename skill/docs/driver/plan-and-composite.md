# Driver: `awaiting_plan` and `awaiting_composite`

Moved from `SKILL.md` step 6 and the sections on plan-driven and composite stages.

   - **`{ status: "awaiting_plan", at: "<stage>", producer: "<planner stage>", plan_path: "<file>" }`** —
     the run reached a **plan-driven** stage (`plan_tasks:`). Its work is not described by the template:
     it is compiled from the planner's `plan.json` task graph, which only exists now that the planner has
     run. So is everything after it. This is a normal, expected stop — not an error, and **not** a gate
     (no `approved_gates` value passes it).
     In native mode the daemon then runs the tasks itself: in parallel when write sets are disjoint
     (cap `min(plan_tasks.max, settings.max_parallel)`), in plan order otherwise. Each task is held
     to its own `files`; an out-of-scope write is restored and fails the task. See
     `docs/agents-reference.md` §7.1.
     1. `aidp run record-resume --run <run_id> --workflow-run-id <runId>` — persist the resume anchor.
     2. `aidp workflow emit --run <run_id>` — `aidp` loads the plan, validates the task graph (unknown
        deps, cycles), **inserts an ordering wherever two tasks would write the same file**, and compiles
        the tasks plus the rest of the pipeline. If the plan is malformed the command **fails and says
        what to fix** — the plan is machine input, so the fix is to re-run the planner (or fix the
        template), never to hand-edit `workflow.js`.
     3. `aidp workflow plan-status --run <run_id> --format json-pretty` — optional and cheap: show the
        user how the work was parallelised (tasks, waves, concurrency cap, every inserted ordering and
        why). Worth doing: this is the run's real execution plan.
     4. Re-invoke `Workflow` with `{ scriptPath, resumeFromRunId: "<runId>" }` (plus
        `args.approved_gates` if a gate was approved earlier in this run). The cached prefix replays
        instantly; only the newly-compiled tasks and tail actually run. Then repeat from step 6.
   - **`{ status: "awaiting_composite", at: "<stage>", composite: "<name>" }`** — the run reached the
     entry of a composite (`type: pipeline`) stage, e.g. `review` in `dev-aidp` (archived), and stopping here was
     actually necessary: crossing it without stopping would have pushed the current Workflow pass over
     `settings.max_stages_per_pass` (LOC-48, default 10 — see "Composite stages" below). A composite
     small enough to fit under the budget alongside what the pass already accumulated is instead merged
     straight into the surrounding pass and never produces this status at all — so how many separate
     `Workflow` invocations a pipeline like `dev-aidp` (archived) needs depends on the budget, not on how many
     `type: pipeline` stages it declares. Unlike `awaiting_plan`, there is nothing to wait for — the
     composite's stages are already fully known — so this is purely a deliberate size/organisation
     boundary. This is a normal, expected stop — not an error, and **never** a gate: no human is
     asked, and no `approved_gates` value passes it.
     1. `aidp run record-resume --run <run_id> --workflow-run-id <runId> --crossed-boundary <name>` —
        persist the resume anchor AND record this boundary as crossed, in one call.
     2. `aidp workflow emit --run <run_id>` — the boundary is now behind it; `aidp` compiles the
        composite's stages plus everything after, up to the next boundary (another composite, a
        `plan_tasks:` stage, or the end of the pipeline).
     3. Re-invoke `Workflow` with `{ scriptPath, resumeFromRunId: "<runId>" }` (plus
        `args.approved_gates` if a gate was approved earlier in this run). Then repeat from step 6.
## Plan-driven stages — how the plan decides the parallelism

In the `dev-aidp` (archived) and `dev-studio` (archived) templates the planner does not write prose for a human to interpret:
it writes **`plan.json`** (`schema/plan.schema.json`), *one object per task to realize*, each carrying its
own `prompt`/`instructions`, its `needs` (real data dependencies) and its `files` (the task's write set).
The `implement` stage then declares `plan_tasks: { from: "{{ stages.plan.outputs.plan }}", max: N }` and
has **no work of its own** — `aidp` compiles it from the plan:

- every task becomes one sub-agent, dispatched as soon as *its own* dependencies finish (no wave barrier);
- tasks whose write sets are disjoint run **in parallel** in one shared working tree, up to `max`;
- tasks that would write the same file are **serialized automatically**, and the reason is logged;
- files listed in the plan's `shared_files` are off-limits to every task: each describes the change it
  needs in `follow_ups` and a final **merge sub-agent** applies them all, builds, runs the suite, and
  produces the stage's declared outputs;
- production code **and** tests are tasks of the same plan (`kind: code` / `tests`), so there is no
  separate stack-specific test stage.

The consequence for you as the driver: a plan-driven run compiles in **two passes** and therefore needs one
extra `emit` + resume round-trip (the `awaiting_plan` branch above). Nothing else changes.

## Composite stages — one Workflow pass per `type: pipeline`, *unless it fits the budget* (LOC-48)

A stage declared `type: pipeline, uses: <other pipeline>` (e.g. `dev-aidp` (archived)'s `review`, which reuses
`templates/legacy/review.yaml`) is inlined by `aidp` at `run init` — by the time a script is compiled, its
axes/synthesis stages already exist as plain, namespaced stages (`review__review_correctness`, …).

Whether composition folds a composite into whichever pass happens to be compiling depends on
`settings.max_stages_per_pass` (default **10**, close to the Workflow tool's own "keep workflows under
~10 agents" sizing guideline): a composite's entry stage forces its own new Workflow pass only if
crossing it *without* stopping would push the current pass's accumulated stage count over that budget —
exactly like `plan_tasks:` already does unconditionally for `plan`→`implement` (see the
`awaiting_composite` branch above, which is unaffected by this budget). A composite that fits under the
budget alongside what the pass already holds is merged straight through instead: it never produces
`awaiting_composite`, and the driver never learns it was even a `type: pipeline` stage. For `dev-aidp` (archived)
this means small composites like `knowledge` (1 stage) and `knowledge_sync` (2 stages) merge into the
neighbouring pass, while `implement` (a `plan_tasks:` stage, unconditional boundary) still stops on its
own, and `review` (5 stages) still gets its own pass if the accumulated total at that point would
otherwise exceed the budget. Raise `settings.max_stages_per_pass` on a pipeline whose composites are
individually small but numerous enough to still want fewer passes; lower it to force more, smaller passes
on a pipeline whose sub-agents are unusually heavy.

Unlike a plan, there is no artifact to wait for — a composite's shape is fully known before the run even
starts — so crossing a boundary that IS taken is purely mechanical and never involves the user:
`record-resume --crossed-boundary <name>`, re-`emit`, re-invoke `Workflow` with `resumeFromRunId`. A
pipeline with several composites still large enough to each need their own boundary (or a composite
before its `plan_tasks:` stage, or two in a row) simply compiles across more passes, one boundary at a
time, in whatever order they appear — you do not need to plan for this, `aidp` decides it the same way it
decides everything else.
