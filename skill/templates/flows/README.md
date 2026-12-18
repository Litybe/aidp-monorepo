# Flow definitions

This directory holds ticket workflow definitions read by the flow engine
(`aidp flow ...`). They are validated against `schema/flow.schema.json`.

Diagrammes visuels des 11 flows : [docs/flows/index.html](../../../docs/flows/index.html).

They are not v7 pipelines: they carry no `stages:` and must not be run with
`aidp run`. `aidp pipeline list` must not discover them.

## Definitions

Archived flows (`game-code`, `game-bug-code`, `game-test-code`, `game-doc`, `game-art`, `game-bug-art`, `game-test-art`, `game-map`, `game-bug-map`, `game-test-map`, `game-audio`, `perso-delivery`, `*-opus`, `*-free`, `*-hydrogen` code flows, `game-code-lite-*`) live under `templates/legacy/flows/` and archived pipelines (`unity-*`, `doc-*`, `art-produce/review/fix/headless`, `map-produce/review/fix/headless`, `audio-produce`, `bug-write`, `merge-review`, etc.) under `templates/legacy/` (ignored by discovery and `validate --all`).

- `game-full-lite-sonnet.yaml`: the code DEV lane. Worktree, claim, `git.worktree`, `git.branch`, `unity-implement-lite-sonnet` (Sonnet `hermes-claude` `medium`), `review_label`, ONE `unity-review-fix-lite-hydrogen` (`fix_from: review`, Gemini 4 hydrogen `hermes-agy` `medium`), comment, then STOP (`ticket.to_test`, `worktree.remove`). Verdict not `clean`/`fixed` labels `blocked` and escalates.
- `game-test-code-lite-sonnet.yaml`: the code TEST lane (`workspace: project`, Unity Editor open, `unity-editor` resource). `editor-sync.yml` checkout, `verify_loop` (`unity-tests.yml` + `unity-test-lite-sonnet` on Sonnet, `fix` = `unity-review-fix-lite-sonnet` with `fix_from: test` on Sonnet), `merge-review-lite-hydrogen` (Gemini 4 hydrogen, `prepare`/`verdict` Haiku `hermes-claude` `low`, advice only), `editor-sync.yml` restore, `approvals.check`, human/auto merge, `merge-conflict`, `done`.
- `game-bug-code-lite-sonnet.yaml`: the code BUG lane. Claim, worktree, branch `fix/GH-<bug>` from `origin/feat/GH-<parent>`, `unity-implement-lite-sonnet` (Sonnet), `unity-review-fix-lite-hydrogen` (`fix_from: review`, Gemini 4 hydrogen), PR ready, `approvals.check`, auto merge into parent branch (or human gate if `main`/`master`), `gh.issue_close`, `done`, `worktree.remove`. Tested via `game-test-code-lite-sonnet`.
- `game-doc-lite.yaml`: the DOC lane. Claim, worktree, branch, `doc-write-lite-sonnet` (Sonnet `hermes-claude` `medium`), ONE `doc-review-fix-lite-hydrogen` (Gemini 4 hydrogen `hermes-agy` `medium`, review then fix of blocking findings only), no Unity test, `approvals.check`, human/auto merge, `done`, `worktree.remove`.
- `game-art-lite.yaml`, `game-map-lite.yaml`: the content DEV lanes (worktree, `art-produce-lite-hydrogen`/`map-produce-lite-hydrogen` on Gemini 4 hydrogen `hermes-agy` `medium`, ONE `art-review-fix-lite-sonnet`/`map-review-fix-lite-sonnet` on Sonnet `hermes-claude` `medium`, `art-meta` on Haiku `hermes-claude` `low` for `game-art-lite`, `ticket.to_test`, `worktree.remove`).
- `game-bug-art-lite.yaml`, `game-bug-map-lite.yaml`: content bug lanes (`art-produce-lite-hydrogen`/`map-produce-lite-hydrogen` on Hydrogen, `art-review-fix-lite-sonnet`/`map-review-fix-lite-sonnet` on Sonnet, `art-meta` on Haiku for `game-bug-art-lite`, `approvals.check`, auto merge into parent branch).
- `game-test-art-lite.yaml`, `game-test-map-lite.yaml`: the HEADLESS content test lanes (worktree, no Unity Editor, `art-headless-lite-hydrogen`/`map-headless-lite-hydrogen` on Gemini 4 hydrogen, `bug.create` on failure, `merge-review-lite-sonnet` on Sonnet with `prepare`/`verdict` Haiku advice only, `approvals.check`, merge).
- `game-audio-lite.yaml`: claim, worktree, branch, `audio-produce-lite-hydrogen` (music/loop/sfx via `audio/aidp_audio.py`, Gemini 4 hydrogen), `audio-review-fix-lite-sonnet` (Sonnet), `approvals.check`, human `merge_approval`, `merge_loop`, `done`, `worktree.remove`.

The `game-*` flows share phases (Préparation, Réalisation, Revue, Passage en test, Test Unity, Merge, Nettoyage) and label the issue with `gh.issue_label` (`in-progress`, `review`, `to-test`, `testing`, `awaiting-merge`, `done`, `blocked`). They need the daemon features `gh.issue_label`, `gh.issue_comment`, `gh.pr_ready`, `ticket.to_test`, `unity.refresh` (`game-test-code-lite-sonnet`), the step key `resource`, the `{{ }}` templates in `with` and the outputs `steps.<id>.outputs.{verdict,passed,...}` (C9); `aidp flow validate` on a daemon without them reports exactly those. `routing.yaml` gives each route a `test_flow:` next to its `flow:`.

Workspace of `game-test-code-lite-sonnet` (`workspace: project`): no worktree. Every step runs in the main checkout of the project, where the Unity Editor is open.
- `checkout` (`git.checkout`) is the first step. Dirty checkout: output `blocked: true`, then `checkout_label` (`aidp:blocked`), `checkout_comment` (the file list) and `fail` (business, `blocked: dirty-checkout`). Clean: `git switch` to the issue branch (the one the dev flow pushed).
- `refresh` (`unity.refresh`) comes right after: `aidp flow unity-refresh` drops one compile gate request (C1) in the checkout and waits for the result, so the editor's reimport and recompilation of the new branch end before the test stage. Outputs `ok`, `errors`, `warnings`, `duration_ms`, `request_id`. Compile errors are not a stop (the test stage reports them). No Unity project or no editor open on the checkout: the step is skipped (`reason`: `not-a-unity-project` / `unity-editor-closed`) and the test stage decides. Editor silent (no result in 600 s, or a heartbeat `.aidp/editor/heartbeat.json` older than 30 s outside a domain reload): `blocked: true`, then `refresh_label`, `refresh_comment` (the message, with the last heartbeat) and `fail` (business, `blocked: unity-editor`).
- Lock: the run holds the project's `unity-editor` resource from `checkout` until `restore` (`git.restore`, placed before the human merge approval); a second test flow waits `waiting_external` on its `checkout`. When the run ends `escalated`, `failed` or cancelled the daemon runs `git.restore` itself. `git.restore` returns to the base branch only when the checkout is clean; otherwise it leaves it and comments on the issue. Stages never switch branch (`unity-verify.md`: `blocked: unity-branch`).

Workspace of `game-test-art-lite` and `game-test-map-lite` (headless): a worktree per ticket, like the dev lane, so the main checkout and the Unity Editor are never touched and a test lane run does not hold `unity-editor`.
- `git.worktree` (`worktrees ensure`) then `git.branch`. Caveat verified in the gateway code: `worktree.remove` of the dev flow deletes the local branch `feat/GH-<n>`; `git.worktree` then creates it again from the default branch, and `git.branch` finds the local ref and does not switch to `origin/feat/GH-<n>`. The first stage (`prepare`) of `art-headless-lite-hydrogen` / `map-headless-lite-hydrogen` therefore runs `git fetch origin <branch>` and `git merge --ff-only origin/<branch>` (not fast-forwardable: `blocked: branch-diverged`). A fix in the gateway (`git.branch` or `ensure` resetting a fresh branch to `origin/<branch>`) would make that step redundant.
- The tests run no Unity: file checks (PNG, `.aseprite`, `.ldtk`), Aseprite MCP lint / `unity_validate`, `pixellab_fidelity.py`, the scripts of the `ldtk`, `map-world-design`, `map-room-design` skills. A criterion that needs Unity is reported `deferred` and never fails the test.
- `.meta`: `scripts/unity_meta.py` creates the missing `.meta` of the files added by the PR (`.png`, `.aseprite`, `.cs`, `.json`, new folders) from a real `.meta` of the base branch, with a new GUID and the project import settings; an existing `.meta` is only checked. The test commits and pushes them on the PR branch. The art dev flows (`game-art-lite`, `game-bug-art-lite`) have no test lane: their `art-meta` step runs the same script and commits and pushes the created `.meta` before the PR is marked ready; a failure is a warning, the repository's `.meta` CI check stays the safety net.
- `worktree.remove` (`on_error: warn`) ends the flow, as in the dev lane.

Automatic merge: every flow that merges runs `approvals.check` (step `policy`) before its human `merge_approval`. It asks the approvals policy of the repository (`.aidp/approvals.yml`, or the legacy `.claude/approvals.yml`, on the default branch, the Claude Approvals format, evaluated by `aidp gh pr-policy`). When the policy answers `auto_merge: true` the human step is skipped and `gh.merge` is pinned to the commit the policy read; in every other case (observe mode, no policy file, a policy that does not approve, a failed read) the human approves as before. `game-doc-lite` and the `game-bug-*` flows give the verdict of their review-fix step as `claude/code_review`. The `game-test-*` flows push fixes or run headless verification, so they run `merge-review-lite-hydrogen` (code) or `merge-review-lite-sonnet` (art/map) just before the merge (step `merge_review`, `on_error: warn`, `prepare`/`verdict` on Haiku `hermes-claude` `low`) and give its verdict, with the commit it read (`reviewed_sha`: a verdict on another commit than the head is ignored). `merge-review-lite-*` is its own pipeline (`templates/merge-review-lite-{hydrogen,sonnet}.yaml`), agent (`agents/merge-reviewer.md`) and skill (source in `skills/merge-review/`; like every skill it is read from `~/.claude/skills`, so copy the folder there), apart from the lane reviews: one round, read only, no fix loop, no round counter, none of their markers, nothing written on GitHub by the agent. It reads the PR through GitHub at its head commit, never from the checkout, so it is the same in a worktree and in the project checkout. The step `merge_review_comment` (`gh.pr_comment`) posts its report `merge-review.md`, marked `<!-- aidp:merge-review head=<sha> -->`. A `need-fix` fixes nothing: the policy does not approve and the human decides with the report on the PR. Needs `aidp` 7.14.0 (`approvals.check`).

Daemon facts the flows rely on:


- Pipeline inputs: for a GitHub-mirrored ticket the daemon passes `issue` (the number), `track`, `route` and `feature` to every `pipeline` step itself; no `with: { issue: ... }` is needed. A flow `inputs.track` would not be the ticket track, so none is declared.
- Loops: `max` is a literal 2 (the schema wants a u32) kept equal to `settings.max_*_rounds`. A loop ended by `max` alone escalates the run at once and nothing after it runs, so each `until` also stops on `!(steps.<loop>.iteration < settings.max_*_rounds)`; the steps after the loop then run when the result is not good: label `blocked`, then `fail` with `with: { kind: business, message }`, which ends the run `escalated` (a plain `fail` would end it `failed`, a technical error).
- Review handoff: lite flows use single-stage `*-review-fix-lite-*` pipelines (review + blocking fix in one stage; `unity-review-fix-lite-*` posts its GitHub review when needed).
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
| `game-art-lite`, `game-map-lite` | `review_label`, keeps worktree and branch | | |
| `game-bug-code-lite-sonnet`, `game-doc-lite` | `review_label`, keeps worktree and branch | | `ready`, keeps worktree and branch |
| `game-bug-map-lite` | `review_label`, keeps worktree and branch | | `ready`, keeps worktree and branch |
| `game-bug-art-lite` | `review_label`, keeps worktree and branch | | `ready`, assumes `review_fix.verdict: clean` |
| `game-test-code-lite-sonnet` | | `test_label`, keeps sync steps | `merge_review`, assumes `test.passed: true`, `checks.passed: true` |
| `game-test-art-lite`, `game-test-map-lite` | | `test_label`, keeps worktree and branch | `ready`, assumes `test.passed: true` |

A new step a condition after an entry reads must get its assumed output in that entry.

## Merge conflict fallback

Every flow that merges (`game-test-*`, `game-bug-*`, `game-doc-lite`, `game-audio-lite`) wraps `gh.merge` in a `merge_loop` (`max: 2`,
`settings.max_merge_rounds: 2`). When the PR conflicts with its base and nothing else closes its gate, `gh.merge` no longer fails: it
ends with `merged: false`, `conflict: true` (daemon 7.7.0 or newer; an older daemon still fails the step, as before). The next round
runs `merge-conflict` (`templates/merge-conflict.yaml`, one stage on Sonnet at effort `low`): it merges `origin/<base>` into the PR
branch in its own temporary worktree (never the flow's checkout, never a rebase or a force push), resolves the conflicted files, pushes,
then `gh.merge` runs again on the new head. Still not merged: label `blocked` (`merge_blocked`) and run `escalated` (`merge_escalate`).
The step id stays `merge`, so the ticket goes `done` only on a real merge (`done` and `gh.issue_close` carry `when: steps.merge.outputs.merged == true`). Every flow with `gh.merge` has an unconditional `merge_approval` (`kind: human`) right before `merge_loop`; the test flows only run it when `test.passed == true`, which is the only path to `gh.merge`.

## Bug tickets (failed test)

`game-test-art-lite` and `game-test-map-lite` have no fix loop; `game-test-code-lite-sonnet` fixes first in its own lane (loop `unity-test-lite-sonnet` <-> `unity-review-fix-lite-sonnet` `fix_from: test`, 2 fixes, only when `fixable`). A failed test (`passed == false`) runs `bug.create`: bug issue labelled `bug` and `bug:code|art|map`, title `fix(GH-<n>): <summary>`, sub-issue of the ticket, marker `<!-- aidp:bug parent=<n> base=feat/GH-<n> -->` in its body. The ticket goes back to `to-test` and waits (open blocker `waiting-on:GH-<bug>`); the run ends `done`. (`bug-write` is archived under `templates/legacy/`.) The bug flows read these sections: their CA-n are the criteria. A test without verdict (neither true nor false) blocks the issue. A 4th bug (`capped`, cap 3) labels the ticket `blocked` and ends the run `escalated`.

- `game-bug-code-lite-sonnet.yaml`, `game-bug-art-lite.yaml`, `game-bug-map-lite.yaml`: claim, worktree, branch `fix/GH-<bug>` from `origin/feat/GH-<parent>`, produce/implement (`unity-implement-lite-sonnet` on Sonnet; `art-produce-lite-hydrogen` / `map-produce-lite-hydrogen` on Hydrogen), ONE review-fix (`unity-review-fix-lite-hydrogen` on Hydrogen; `art-review-fix-lite-sonnet` / `map-review-fix-lite-sonnet` on Sonnet), then `gh.pr_ready`, label `awaiting-merge`, the human gate `merge_approval`, which only applies when the PR targets `main`/`master` (a bug PR into `feat/GH-<parent>` merges automatically), `merge_loop` (`gh.merge` into `feat/GH-<parent>`), then `done` and `gh.issue_close` only when `steps.merge.outputs.merged == true`. Review-fix not `clean`/`fixed`: `game-bug-code-lite-sonnet` and `game-bug-map-lite` label `blocked`, run `escalated`, nothing merged; `game-bug-art-lite` comments the open findings and still waits on the human gate.
- The pipelines (`unity-*`, `art-*`, `map-*`) take the input `base_branch` (filled from the ticket) and pass it as `context.baseBranch`: the PR targets that branch, never `main`.
- When the bug is closed the parent is free: the dispatcher starts the test flow again. The PR of the parent toward `main` stays a human merge.
- `routing.yaml` (Vault, patch by hand): rules at the top `labels: [bug:code] -> pixelhood-bug-code`, `bug:art -> pixelhood-bug-art`, `bug:map -> pixelhood-bug-map`; repos `pixelhood-bug-code: { route: code, flow: game-bug-code-lite-sonnet, track: bug }`, `pixelhood-bug-art: { route: art, flow: game-bug-art-lite }`, `pixelhood-bug-map: { route: map, flow: game-bug-map-lite }`, without `test_flow`. An existing `pixelhood-bug` entry stays for bugs filed by hand.
- `game-audio-lite.yaml`: claim, worktree, branch, `audio-produce-lite-hydrogen` (music, loop, sfx composed by code with `audio/aidp_audio.py`, Hydrogen), `audio-review-fix-lite-sonnet` (Sonnet), then `ready`, `awaiting-merge`, `policy`, human `merge_approval` (the human listens to the audio first), `merge_loop`, `done`, `clean`. Routing: `pixelhood-audio: { route: audio, flow: game-audio-lite }`. The agents `audio-director` and `audio-producer` (`skill/agents/`) must be copied to `~/.claude/agents` like the `pixel-*` agents. Needs the Rust `audio` route.
- Needs the daemon actions `bug.create` and `gh.issue_close`, and GitHub sub-issues enabled on the repo.

## Lite flows (`*-lite-*`)

Active lite pipelines and flows are hand-edited (listed in `HAND_EDITED` of `scripts/gen_lite_pipelines.py`; `sonnet` = `hermes-claude` `medium`, `hydrogen` = `hermes-agy` `medium`). Legacy benchmark variants (`*-opus`, `*-free`, `*-hydrogen` code flows, `game-code-lite-*`) are archived under `templates/legacy/`.
