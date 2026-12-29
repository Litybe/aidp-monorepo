# Flow definitions

This directory holds ticket workflow definitions read by the flow engine
(`aidp flow ...`). They are validated against `schema/flow.schema.json`.

Diagrammes visuels des 11 flows archivés (`legacy/`) : [docs/flows/index.html](../../../docs/flows/index.html). Les flows actifs (`-goal`) n'ont pas de diagramme.

They are not v7 pipelines: they carry no `stages:` and must not be run with
`aidp run`. `aidp pipeline list` must not discover them.

## Definitions

Archived (`*-lite-*`, `dev-aidp`, `dev-studio`, `issue-refine`, `knowledge-init` / `knowledge-read` / `knowledge-update`, `review`, `game-code`, `game-bug-code`, `game-test-code`, `game-doc`, `game-art`, `game-bug-art`, `game-test-art`, `game-map`, `game-bug-map`, `game-test-map`, `game-audio`, `perso-delivery`, `*-opus`, `*-free`, `*-helium` code flows, `game-code-lite-*`): flows under `templates/legacy/flows/`, pipelines under `templates/legacy/` (ignored by discovery and `validate --all`). The active family is `-goal`, listed below. The `game-*-lite*` pages are in `docs/flows/legacy/`.

- `game-full-goal.yaml`: the code DEV lane. Worktree, claim, `git.worktree`, `git.branch`, `unity-implement-goal` (Sonnet `hermes-claude` `medium`), `ticket.to_test`, `worktree.remove`. No review pipeline and no merge: the change is reviewed by someone who did not write it before the hand back. The test lane is `game-test-code-goal`.
- `game-test-code-goal.yaml`: the code TEST lane, in a worktree (no Unity Editor open). `verify_loop` (max 3): `gh.workflow_run` on `unity-tests.yml` (CI), `ci_fix`, `pr.checks`, `unity-test-and-fix-goal` (Sonnet), `test_comment`; then `ready`, `merge_review` (`merge-review-lite-helium`, Helium, advice only), `merge_review_comment`, `await`, `merge_approval`, `merge_loop` (with `merge-conflict`), `done`.
- `game-bug-code-goal.yaml`: the code BUG lane. Claim, worktree, branch `fix/GH-<bug>` from `origin/feat/GH-<parent>`, `unity-implement-goal`, `ci` (`unity-tests.yml` on `fix/`), `checks`, `ready`, `merge_review` (`merge-review-lite-helium`), `policy` (`approvals.check`), `merge_approval`, `merge_loop` into the parent branch, `done`, `gh.issue_close`, `worktree.remove`. Tested via `game-test-code-goal`.
- `game-doc-goal.yaml`: the DOC lane. Claim, worktree, branch, `doc-write-goal` (Sonnet `hermes-claude` `medium`), `review_comment`; a verdict that is not `clean` nor `fixed` labels `blocked` and escalates (`review_label`, `review_escalate`). Then `ready`, `await`, `policy`, `merge_approval`, `merge_loop`, `done`, `worktree.remove`. No Unity test.
- `game-art-goal.yaml`, `game-map-goal.yaml`: the content DEV lanes. Worktree, `art-produce-goal` / `map-produce-goal` (Gemini 4 Helium `hermes-agy` `medium`), `review_comment`, `review_label` / `review_escalate` (same rule as the doc lane), `art-meta` (Haiku `hermes-claude` `low`) for `game-art-goal` only, `ticket.to_test`, `worktree.remove`.
- `game-bug-art-goal.yaml`, `game-bug-map-goal.yaml`: the content bug lanes: `art-produce-goal` / `map-produce-goal` (Helium), the same review steps, `art-meta` for `game-bug-art-goal` only, `ready`, `await`, `merge_approval`, `merge_loop` into the parent branch, `done`, `gh.issue_close`, `worktree.remove`.
- `game-test-art-goal.yaml`, `game-test-map-goal.yaml`: the HEADLESS content test lanes (worktree, no Unity Editor). `verify_loop` (max 5): `art-headless-goal` / `map-headless-goal` (Helium), `test_comment`, and the fix `art-review-fix-goal` / `map-review-fix-goal` (Sonnet `hermes-claude` `medium`, `fix_from: test`); then `ready`, `merge_review` (`merge-review-lite-sonnet`, Sonnet, advice only), `await`, `merge_approval`, `merge_loop`, `done`.
- `game-audio-goal.yaml`: claim, worktree, branch, `audio-produce-goal` (music, loop, sfx composed by code with `audio/aidp_audio.py`, Helium), `review_comment` / `review_label` / `review_escalate`, `ready`, `checks`, `merge_review` (`merge-review-lite-sonnet`, Sonnet), `merge_approval` (the human listens to the audio first), `merge_loop`, `done`, `clean`. Routing: `pixelhood-audio: { route: audio, flow: game-audio-goal }`. The agents `audio-director` and `audio-producer` (`skill/agents/`) must be copied to `~/.claude/agents` like the `pixel-*` agents. Needs the Rust `audio` route.
- `dependabot-auto.yaml`: the Dependabot lane, not a game flow. Deterministic verify (once), rebase on conflict, squash merge of a green patch/minor bump. Anything else (major, red verify, unresolved conflict): label `aidp:blocked` and comment.

The `game-*` flows share phases (Préparation, Réalisation, Revue, Passage en test, Test Unity, Merge, Nettoyage) and label the issue with `gh.issue_label` (`in-progress`, `review`, `to-test`, `testing`, `awaiting-merge`, `done`, `blocked`). They need the daemon features `gh.issue_label`, `gh.issue_comment`, `gh.pr_ready`, `ticket.to_test`, `unity.refresh` (archived `game-test-code-lite-sonnet` only), the step key `resource`, the `{{ }}` templates in `with` and the outputs `steps.<id>.outputs.{verdict,passed,...}` (C9); `aidp flow validate` on a daemon without them reports exactly those. `routing.yaml` gives each route a `test_flow:` next to its `flow:`.

Workspace of the archived `game-test-code-lite-sonnet` (`workspace: project`; the `-goal` code test lane works in a worktree): no worktree. Every step runs in the main checkout of the project, where the Unity Editor is open.
- `checkout` (`git.checkout`) is the first step. Dirty checkout: output `blocked: true`, then `checkout_label` (`aidp:blocked`), `checkout_comment` (the file list) and `fail` (business, `blocked: dirty-checkout`). Clean: `git switch` to the issue branch (the one the dev flow pushed).
- `refresh` (`unity.refresh`) comes right after: `aidp flow unity-refresh` drops one compile gate request (C1) in the checkout and waits for the result, so the editor's reimport and recompilation of the new branch end before the test stage. Outputs `ok`, `errors`, `warnings`, `duration_ms`, `request_id`. Compile errors are not a stop (the test stage reports them). No Unity project or no editor open on the checkout: the step is skipped (`reason`: `not-a-unity-project` / `unity-editor-closed`) and the test stage decides. Editor silent (no result in 600 s, or a heartbeat `.aidp/editor/heartbeat.json` older than 30 s outside a domain reload): `blocked: true`, then `refresh_label`, `refresh_comment` (the message, with the last heartbeat) and `fail` (business, `blocked: unity-editor`).
- Lock: the run holds the project's `unity-editor` resource from `checkout` until `restore` (`git.restore`, placed before the human merge approval); a second test flow waits `waiting_external` on its `checkout`. When the run ends `escalated`, `failed` or cancelled the daemon runs `git.restore` itself. `git.restore` returns to the base branch only when the checkout is clean; otherwise it leaves it and comments on the issue. Stages never switch branch (`unity-verify.md`: `blocked: unity-branch`).

Workspace of `game-test-art-goal` and `game-test-map-goal` (headless): a worktree per ticket, like the dev lane, so the main checkout and the Unity Editor are never touched and a test lane run does not hold `unity-editor`.
- `git.worktree` (`worktrees ensure`) then `git.branch`. Caveat verified in the gateway code: `worktree.remove` of the dev flow deletes the local branch `feat/GH-<n>`; `git.worktree` then creates it again from the default branch, and `git.branch` finds the local ref and does not switch to `origin/feat/GH-<n>`. The headless pipelines (`art-headless-goal` / `map-headless-goal`) therefore start by running `git fetch origin <branch>` and `git merge --ff-only origin/<branch>` (not fast-forwardable: `blocked: branch-diverged`). A fix in the gateway (`git.branch` or `ensure` resetting a fresh branch to `origin/<branch>`) would make that step redundant.
- The tests run no Unity: file checks (PNG, `.aseprite`, `.ldtk`), Aseprite MCP lint / `unity_validate`, `pixellab_fidelity.py`, the scripts of the `ldtk`, `map-world-design`, `map-room-design` skills. A criterion that needs Unity is reported `deferred` and never fails the test.
- `.meta`: `scripts/unity_meta.py` creates the missing `.meta` of the files added by the PR (`.png`, `.aseprite`, `.cs`, `.json`, new folders) from a real `.meta` of the base branch, with a new GUID and the project import settings; an existing `.meta` is only checked. The test commits and pushes them on the PR branch. The art dev flows (`game-art-goal`, `game-bug-art-goal`) run no headless test themselves: their `art-meta` step runs the same script and commits and pushes the created `.meta` before the PR is marked ready; a failure is a warning, the repository's `.meta` CI check stays the safety net.
- `worktree.remove` (`on_error: warn`) ends the flow, as in the dev lane.

Automatic merge: every flow that merges runs `approvals.check` (step `policy`) before its human `merge_approval`. It asks the approvals policy of the repository (`.aidp/approvals.yml`, or the legacy `.claude/approvals.yml`, on the default branch, the Claude Approvals format, evaluated by `aidp gh pr-policy`). When the policy answers `auto_merge: true` the human step is skipped and `gh.merge` is pinned to the commit the policy read; in every other case (observe mode, no policy file, a policy that does not approve, a failed read) the human approves as before. The `game-test-*` flows push fixes or run headless verification, so they run `merge-review-lite-helium` (code) or `merge-review-lite-sonnet` (art/map) just before the merge (step `merge_review`, `on_error: warn`, `prepare`/`verdict` on Haiku `hermes-claude` `low`) and give its verdict, with the commit it read (`reviewed_sha`: a verdict on another commit than the head is ignored). `merge-review-lite-*` is its own pipeline (`templates/merge-review-lite-{helium,sonnet}.yaml`), agent (`agents/merge-reviewer.md`) and skill (source in `skills/merge-review/`; like every skill it is read from `~/.claude/skills`, so copy the folder there), apart from the lane reviews: one round, read only, no fix loop, no round counter, none of their markers, nothing written on GitHub by the agent. It reads the PR through GitHub at its head commit, never from the checkout, so it is the same in a worktree and in the project checkout. The step `merge_review_comment` (`gh.pr_comment`) posts its report `merge-review.md`, marked `<!-- aidp:merge-review head=<sha> -->`. A `need-fix` fixes nothing: the policy does not approve and the human decides with the report on the PR. Needs `aidp` 7.14.0 (`approvals.check`).

Daemon facts the flows rely on:


- Pipeline inputs: for a GitHub-mirrored ticket the daemon passes `issue` (the number), `track`, `route` and `feature` to every `pipeline` step itself; no `with: { issue: ... }` is needed. A flow `inputs.track` would not be the ticket track, so none is declared.
- Loops: `max` is a literal 2 (the schema wants a u32) kept equal to `settings.max_*_rounds`. A loop ended by `max` alone escalates the run at once and nothing after it runs, so each `until` also stops on `!(steps.<loop>.iteration < settings.max_*_rounds)`; the steps after the loop then run when the result is not good: label `blocked`, then `fail` with `with: { kind: business, message }`, which ends the run `escalated` (a plain `fail` would end it `failed`, a technical error).
- Review handoff: the `-goal` produce and implement pipelines are not followed by a review-fix pipeline. The review is done by someone who did not write the change, its verdict is posted with `review_comment` (`gh.issue_comment`), and `review_label` / `review_escalate` label the issue `blocked` when it is not `clean` nor `fixed`. The test lanes fix with `art-review-fix-goal` / `map-review-fix-goal` (`fix_from: test`) or `unity-test-and-fix-goal`.
- No progress: a fix that pushes nothing after a `need-fix` ends the loop at once (`until` reads `steps.fix.outputs.pushed`), instead of replaying the same fix in the next round; the usual end-of-loop steps then run (blocked + escalated).
- The last round: a `need-fix` verdict (or a failed test) of the last round is followed by its fix, then no new review; the issue is `blocked` and a human looks.
- Comments: `gh.issue_comment` `with.body` takes `{{ steps.<id>.outputs.<key> }}` (rendered when the step starts; a missing key gives an empty text), `cost_footer: true` appends the cost line.

Always name the flow when you start one: the flow the daemon starts when the request names none
(`ticket-delivery`) is no longer part of this skill.

## Forced moves (`entries:`)

A ticket can be forced by hand to any board column (`POST /api/tickets/:key/force`, the board's « Forcer vers… », daemon
7.11.0 or newer). For `review`, `testing` and `merge` the daemon restarts the route's flow from the entry of that name: the
top-level steps before `step` are skipped (reason `forced`), the `keep` steps still run, and `outputs` are assumed for the
skipped steps so the conditions after `step` hold. Every flow declares the entries it can land on:

| Flow | `review` | `testing` | `merge` |
|---|---|---|---|
| `game-audio-goal`, `game-bug-art-goal`, `game-bug-code-goal`, `game-bug-map-goal`, `game-doc-goal` | | | `ready`, keeps worktree and branch |
| `game-test-code-goal` | | `test_label`, keeps worktree and branch | `merge_review`, assumes `test_and_fix.passed: true`, `checks.passed: true` |
| `game-test-art-goal`, `game-test-map-goal` | | `test_label`, keeps worktree and branch | `merge_review`, assumes `test.passed: true`, `checks.passed: true` |

A new step a condition after an entry reads must get its assumed output in that entry.

## Merge conflict fallback

Every flow that merges (`game-test-*`, `game-bug-*`, `game-doc-goal`, `game-audio-goal`) wraps `gh.merge` in a `merge_loop` (`max: 2`,
`settings.max_merge_rounds: 2`). When the PR conflicts with its base and nothing else closes its gate, `gh.merge` no longer fails: it
ends with `merged: false`, `conflict: true` (daemon 7.7.0 or newer; an older daemon still fails the step, as before). The next round
runs `merge-conflict` (`templates/merge-conflict.yaml`, one stage on Sonnet at effort `low`): it merges `origin/<base>` into the PR
branch in its own temporary worktree (never the flow's checkout, never a rebase or a force push), resolves the conflicted files, pushes,
then `gh.merge` runs again on the new head. Still not merged: label `blocked` (`merge_blocked`) and run `escalated` (`merge_escalate`).
The step id stays `merge`, so the ticket goes `done` only on a real merge (`done` and `gh.issue_close` carry `when: steps.merge.outputs.merged == true`). Every flow with `gh.merge` has an unconditional `merge_approval` (`kind: human`) right before `merge_loop`; the test flows only run it when `test.passed == true`, which is the only path to `gh.merge`.

## Failed tests and bug tickets

`game-test-art-goal` and `game-test-map-goal` fix inside their `verify_loop` (`art-review-fix-goal` / `map-review-fix-goal`, `fix_from: test`, `max_fix_rounds: 4`); `game-test-code-goal` runs `unity-test-and-fix-goal` inside its `verify_loop` (max 3). A test still failing after the rounds labels the issue `blocked` and ends the run `escalated`: no active flow opens a bug ticket (`bug.create` is only used by archived flows). The bug flows below start from a bug issue labelled `bug:code|art|map`; its CA-n are the criteria.

- `game-bug-code-goal.yaml`, `game-bug-art-goal.yaml`, `game-bug-map-goal.yaml`: claim, worktree, branch `fix/GH-<bug>` from `origin/feat/GH-<parent>`, produce/implement (`unity-implement-goal` on Sonnet; `art-produce-goal` / `map-produce-goal` on Helium), then `gh.pr_ready`, label `awaiting-merge`, the human gate `merge_approval`, `merge_loop` (`gh.merge` into `feat/GH-<parent>`), then `done` and `gh.issue_close` only when `steps.merge.outputs.merged == true`. The art and map bug flows run `review_comment` / `review_label` first (a verdict not `clean` nor `fixed` labels `blocked` and escalates); `game-bug-code-goal` runs CI (`unity-tests.yml` on `fix/`), checks and `merge_review` instead. The header of `game-bug-code-goal` says a merge into a parent branch is automatic only when merge-review says `done`; otherwise a person decides.
- The pipelines (`unity-*`, `art-*`, `map-*`) take the input `base_branch` (filled from the ticket) and pass it as `context.baseBranch`: the PR targets that branch, never `main`.
- When the bug is closed the parent is free: the dispatcher starts the test flow again. The PR of the parent toward `main` stays a human merge.
- `routing.yaml` (Vault, patch by hand): rules at the top `labels: [bug:code] -> pixelhood-bug-code`, `bug:art -> pixelhood-bug-art`, `bug:map -> pixelhood-bug-map`; repos `pixelhood-bug-code: { route: code, flow: game-bug-code-goal, track: bug }`, `pixelhood-bug-art: { route: art, flow: game-bug-art-goal }`, `pixelhood-bug-map: { route: map, flow: game-bug-map-goal }`, without `test_flow`. An existing `pixelhood-bug` entry stays for bugs filed by hand.
- Needs the daemon action `gh.issue_close`.

## Goal family (`-goal`)

The `-goal` pipelines and flows are the active family. Each is the goal-first variant of an archived `*-lite-*` one: same inputs, same outputs read by the flow, same limits; it states what to deliver and how success is judged, and leaves the way to work to the agent. `sonnet` = `hermes-claude` `medium`, `helium` = `hermes-agy` `medium`, `low` = `hermes-claude` `low`. The archived `*-lite-*` templates are under `templates/legacy/`; the old `gen_lite_pipelines.py` generator is gone.
