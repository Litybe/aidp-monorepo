# Flow definitions

This directory holds ticket workflow definitions read by the flow engine
(`aidp flow ...`). They are validated against `schema/flow.schema.json`.

They are not v7 pipelines: they carry no `stages:` and must not be run with
`aidp run`. `aidp pipeline list` must not discover them.

## Definitions

- `perso-delivery.yaml`: the delivery flow of a local ticket in a personal GitHub repo with no CI: worktree, branch, `dev-unity` (the `unity-issue-workflow` agents: implement and open the draft PR, playtest in the Unity Editor), `review-unity` (GitHub review), `fix-review-unity` (fixes), PR ready, human merge, cleanup. No `ci` block. Start it with `POST /api/tickets/:key/flow` and the body `{"flow": "perso-delivery"}`.
- `game-code.yaml`, `game-art.yaml`, `game-map.yaml`: the DEV lane. Worktree (the default workspace), several in parallel (`dispatcher.slots`). Claim, `git.worktree`, `git.branch`, produce (`unity-implement` / `art-produce` / `map-produce`; the ticket `track`, `standard` or `bug`, reaches the pipelines from the daemon), loop review <-> fix (2 rounds; each fix pipeline runs `prepare` -> `plan` (opus, read only, `fix-plan.json`) -> `fix`, which follows the plan), then STOP: `ticket.to_test` (label `aidp:to-test`, ticket phase `to-test`), `worktree.remove`, the flow ends `done`. No compile gate and no test in these stages (`verification.compile = "deferred"`). `game-art.yaml` (and `game-bug-art.yaml`) add a `meta` step (`art-meta`, `pushes: true`, `on_error: warn`) right before `ready`: the art route has no test lane, so this is where the missing `.meta` are created on the PR branch.
- `game-test-code.yaml`: the TEST lane of code issues, the `test_flow` of the route in `routing.yaml`, started by the dispatcher once the issue is `to-test` and the lane of its project is free (`dispatcher.test_slots`, 1). `workspace: project` (see below): `git.checkout`, `unity.refresh`, loop `unity-test` <-> fix with `fix_from: test` (2 rounds), PR ready, `git.restore`, human merge, `done`. The only test flow that uses the Unity Editor: the Editor tests are kept for the issues that change code. The `unity-test` agent does not run the suites: `scripts/unity_tests.py` does (file bridge C8, `filter` of full test names in the request), isolates and reruns each failing test twice, and hands it `unity-tests.json`; only `ko` is triaged, `flaky` and `order_dependent` stay minor.
- `game-test-art.yaml`, `game-test-map.yaml`: the HEADLESS test lane, same `test_flow` role and same dispatcher rules. Worktree (the default workspace, like the dev lane), NO Unity Editor, no `workspace: project`, no `git.checkout` / `unity.refresh` / `git.restore`, no `unity-editor` resource. Steps: `git.worktree`, `git.branch`, loop test (`art-headless` / `map-headless`) <-> fix (`art-fix` / `map-fix`, `fix_from: test`, 2 rounds), PR ready, label `awaiting-merge`, human merge, `done`, `worktree.remove`. The test stage commits and pushes the `.meta` files that `scripts/unity_meta.py` creates (hence `pushes: true`).
- `game-doc.yaml`: `doc-write`, `doc-review` <-> `doc-fix`; worktree, up to the merge, no Unity.

The `game-*` flows share phases (Préparation, Réalisation, Revue, Passage en test, Test Unity, Merge, Nettoyage) and label the issue with `gh.issue_label` (`in-progress`, `review`, `to-test`, `testing`, `awaiting-merge`, `done`, `blocked`). They need the daemon features `gh.issue_label`, `gh.issue_comment`, `gh.pr_ready`, `ticket.to_test`, `unity.refresh` (`game-test-code`), the step key `resource`, the `{{ }}` templates in `with` and the outputs `steps.<id>.outputs.{verdict,passed,...}` (C9); `aidp flow validate` on a daemon without them reports exactly those. `routing.yaml` gives each route a `test_flow:` next to its `flow:`.

Workspace of `game-test-code` (`workspace: project`): no worktree. Every step runs in the main checkout of the project, where the Unity Editor is open.
- `checkout` (`git.checkout`) is the first step. Dirty checkout: output `blocked: true`, then `checkout_label` (`aidp:blocked`), `checkout_comment` (the file list) and `fail` (business, `blocked: dirty-checkout`). Clean: `git switch` to the issue branch (the one the dev flow pushed).
- `refresh` (`unity.refresh`) comes right after: `aidp flow unity-refresh` drops one compile gate request (C1) in the checkout and waits for the result, so the editor's reimport and recompilation of the new branch end before the test stage. Outputs `ok`, `errors`, `warnings`, `duration_ms`, `request_id`. Compile errors are not a stop (the test stage reports them). No Unity project or no editor open on the checkout: the step is skipped (`reason`: `not-a-unity-project` / `unity-editor-closed`) and the test stage decides. Editor silent (no result in 600 s, or a heartbeat `.aidp/editor/heartbeat.json` older than 30 s outside a domain reload): `blocked: true`, then `refresh_label`, `refresh_comment` (the message, with the last heartbeat) and `fail` (business, `blocked: unity-editor`).
- Lock: the run holds the project's `unity-editor` resource from `checkout` until `restore` (`git.restore`, placed before the human merge approval); a second test flow waits `waiting_external` on its `checkout`. When the run ends `escalated`, `failed` or cancelled the daemon runs `git.restore` itself. `git.restore` returns to the base branch only when the checkout is clean; otherwise it leaves it and comments on the issue. Stages never switch branch (`unity-verify.md`: `blocked: unity-branch`).

Workspace of `game-test-art` and `game-test-map` (headless): a worktree per ticket, like the dev lane, so the main checkout and the Unity Editor are never touched and a test lane run does not hold `unity-editor`.
- `git.worktree` (`worktrees ensure`) then `git.branch`. Caveat verified in the gateway code: `worktree.remove` of the dev flow deletes the local branch `feat/GH-<n>`; `git.worktree` then creates it again from the default branch, and `git.branch` finds the local ref and does not switch to `origin/feat/GH-<n>`. The first stage (`prepare`) of `art-headless` / `map-headless` therefore runs `git fetch origin <branch>` and `git merge --ff-only origin/<branch>` (not fast-forwardable: `blocked: branch-diverged`). A fix in the gateway (`git.branch` or `ensure` resetting a fresh branch to `origin/<branch>`) would make that step redundant.
- The tests run no Unity: file checks (PNG, `.aseprite`, `.ldtk`), Aseprite MCP lint / `unity_validate`, `pixellab_fidelity.py`, the scripts of the `ldtk`, `map-world-design`, `map-room-design` skills. A criterion that needs Unity is reported `deferred` and never fails the test.
- `.meta`: `scripts/unity_meta.py` creates the missing `.meta` of the files added by the PR (`.png`, `.aseprite`, `.cs`, `.json`, new folders) from a real `.meta` of the base branch, with a new GUID and the project import settings; an existing `.meta` is only checked. The test commits and pushes them on the PR branch. The art dev flows (`game-art`, `game-bug-art`) have no test lane: their `art-meta` step runs the same script and commits and pushes the created `.meta` before the PR is marked ready; a failure is a warning, the repository's `.meta` CI check stays the safety net.
- `worktree.remove` (`on_error: warn`) ends the flow, as in the dev lane.

Automatic merge: every flow that merges runs `approvals.check` (step `policy`) before its human `merge_approval`. It asks the approvals policy of the repository (`.aidp/approvals.yml`, or the legacy `.claude/approvals.yml`, on the default branch, the Claude Approvals format, evaluated by `aidp gh pr-policy`). When the policy answers `auto_merge: true` the human step is skipped and `gh.merge` is pinned to the commit the policy read; in every other case (observe mode, no policy file, a policy that does not approve, a failed read) the human approves as before. `game-art`, `game-doc` and the `game-bug-*` flows give the verdict of their `review` step as `claude/code_review`. The `game-test-*` flows and `perso-delivery` push fixes after their review, so they run the `merge-review` pipeline just before the merge (step `merge_review`, `on_error: warn`) and give its verdict, with the commit it read (`reviewed_sha`: a verdict on another commit than the head is ignored). `merge-review` is its own pipeline (`templates/merge-review.yaml`), agent (`agents/merge-reviewer.md`) and skill (source in `skills/merge-review/`; like every skill it is read from `~/.claude/skills`, so copy the folder there), apart from the lane reviews: one round, read only, no fix loop, no round counter, none of their markers, nothing written on GitHub by the agent. It reads the PR through GitHub at its head commit, never from the checkout, so it is the same in a worktree and in the project checkout. The step `merge_review_comment` (`gh.pr_comment`) posts its report `merge-review.md`, marked `<!-- aidp:merge-review head=<sha> -->`. A `need-fix` fixes nothing: the policy does not approve and the human decides with the report on the PR. Needs `aidp` 7.14.0 (`approvals.check`).

Daemon facts the flows rely on:


- Pipeline inputs: for a GitHub-mirrored ticket the daemon passes `issue` (the number), `track`, `route` and `feature` to every `pipeline` step itself; no `with: { issue: ... }` is needed. A flow `inputs.track` would not be the ticket track, so none is declared.
- Loops: `max` is a literal 2 (the schema wants a u32) kept equal to `settings.max_*_rounds`. A loop ended by `max` alone escalates the run at once and nothing after it runs, so each `until` also stops on `!(steps.<loop>.iteration < settings.max_*_rounds)`; the steps after the loop then run when the result is not good: label `blocked`, then `fail` with `with: { kind: business, message }`, which ends the run `escalated` (a plain `fail` would end it `failed`, a technical error).
- Review handoff: `art-review`, `map-review` and `doc-review` write `review.md`; the flow posts it on the PR (`gh.pr_comment`, step `review_pr_comment`) before the fix, because the fix reads the review there (`unity-review` posts its own GitHub review). Without a PR comment the fix falls back on the newest `review/findings.json` of the feature, so a fix never starts blind.
- No progress: a fix that pushes nothing after a `need-fix` ends the loop at once (`until` reads `steps.fix.outputs.pushed`), instead of replaying the same fix in the next round; the usual end-of-loop steps then run (blocked + escalated for code and map, `review_left_open` for art).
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
| `game-code`, `game-art`, `game-map` | `review_loop`, keeps worktree and branch | | |
| `game-doc`, `game-bug-code`, `game-bug-map` | `review_loop` | | `ready`, keeps worktree and branch |
| `game-bug-art` | `review_loop` | | `ready`, assumes `review.verdict: done` |
| `game-test-code` | | `test_label`, keeps checkout and refresh with their guards | `ready`, assumes `test.passed: true` |
| `game-test-art`, `game-test-map` | | `test_label`, keeps worktree and branch | `ready`, assumes `test.passed: true` |
| `perso-delivery` | `review` | | `ready` |

A new step a condition after an entry reads must get its assumed output in that entry.

## Merge conflict fallback

Every flow that merges (`game-test-*`, `game-bug-*`, `game-doc`, `perso-delivery`) wraps `gh.merge` in a `merge_loop` (`max: 2`,
`settings.max_merge_rounds: 2`). When the PR conflicts with its base and nothing else closes its gate, `gh.merge` no longer fails: it
ends with `merged: false`, `conflict: true` (daemon 7.7.0 or newer; an older daemon still fails the step, as before). The next round
runs `merge-conflict` (`templates/merge-conflict.yaml`, one stage on Sonnet at effort `low`): it merges `origin/<base>` into the PR
branch in its own temporary worktree (never the flow's checkout, never a rebase or a force push), resolves the conflicted files, pushes,
then `gh.merge` runs again on the new head. Still not merged: label `blocked` (`merge_blocked`) and run `escalated` (`merge_escalate`).
The step id stays `merge`, so the ticket goes `done` only on a real merge (`done` and `gh.issue_close` carry `when: steps.merge.outputs.merged == true`). Every flow with `gh.merge` has an unconditional `merge_approval` (`kind: human`) right before `merge_loop`; the test flows only run it when `test.passed == true`, which is the only path to `gh.merge`.

## Bug tickets (failed test)

`game-test-art` and `game-test-map` (version 2) have no fix loop any more; `game-test-code` (version 4) fixes first in its own lane (loop `unity-test` <-> `unity-fix` `fix_from: test`, 2 fixes, only when `fixable`). A failed test (`passed == false`) runs `bug.create`: bug issue labelled `bug` and `bug:code|art|map`, title `fix(GH-<n>): <summary>`, sub-issue of the ticket, marker `<!-- aidp:bug parent=<n> base=feat/GH-<n> -->` in its body. The ticket goes back to `to-test` and waits (open blocker `waiting-on:GH-<bug>`); the run ends `done`. Before `bug.create` (version 3 of the test flows) the read-only pipeline `bug-write` writes the body: « Issue de base » (parent and PR summary, links), « Description du bug » (expected and obtained values, product defect against environment failure), « Plan à adopter » (files, types, assets, steps), « Critères d'acceptation » (CA-n tied to the scenario or test that proves them, at least « le test qui a échoué passe » and « aucun autre critère du parent ne régresse »). The daemon keeps the marker first and folds the raw report in `<details>` at the end; if `bug-write` fails the bug is created with the raw report alone (`bug.create` needs the daemon with `--body-file`). The bug flows read these sections: their CA-n are the criteria. A test without verdict (neither true nor false) blocks the issue. A 4th bug (`capped`, cap 3) labels the ticket `blocked` and ends the run `escalated`.

- `game-bug-code.yaml`, `game-bug-art.yaml`, `game-bug-map.yaml`: claim, worktree, branch `fix/GH-<bug>` from `origin/feat/GH-<parent>`, produce/implement, review <-> fix loop (2 rounds), then `gh.pr_ready`, label `awaiting-merge`, the human gate `merge_approval`, which only applies when the PR targets `main`/`master` (a bug PR into `feat/GH-<parent>` merges automatically), `merge_loop` (`gh.merge` into `feat/GH-<parent>`), then `done` and `gh.issue_close` only when `steps.merge.outputs.merged == true`. Review not `done`: `game-bug-code` and `game-bug-map` label `blocked`, run `escalated`, nothing merged; `game-bug-art` comments the open findings and still waits on the human gate.
- The pipelines (`unity-*`, `art-*`, `map-*`) take the input `base_branch` (filled from the ticket) and pass it as `context.baseBranch`: the PR targets that branch, never `main`.
- When the bug is closed the parent is free: the dispatcher starts the test flow again. The PR of the parent toward `main` stays a human merge.
- `game-bug-code-lite-hydrogen.yaml`: `game-bug-code` with `unity-implement-lite-hydrogen` then one `unity-review-fix-lite-hydrogen` (`fix_from: review`, no loop); verdict not `clean`/`fixed`: label `blocked`, run `escalated`. Route `pixelhood-bug-lite-hydrogen: { route: code, flow: game-bug-code-lite-hydrogen, test_flow: game-test-code-lite-hydrogen, track: bug }`. The lite test flows sync the editor on `fix/<key>` (`sync_fix`) when `ticket.github.base_branch` is set, else `feat/<key>` (`sync`).
- `routing.yaml` (Vault, patch by hand): rules at the top `labels: [bug:code] -> pixelhood-bug-code`, `bug:art -> pixelhood-bug-art`, `bug:map -> pixelhood-bug-map`; repos `pixelhood-bug-code: { route: code, flow: game-bug-code, track: bug }`, `pixelhood-bug-art: { route: art, flow: game-bug-art }`, `pixelhood-bug-map: { route: map, flow: game-bug-map }`, without `test_flow`. An existing `pixelhood-bug` entry stays for bugs filed by hand.
- `game-audio.yaml`: claim, worktree, branch, `audio-produce` (music, loop, sfx composed by code with `audio/aidp_audio.py`), no review (agents cannot listen), then `ready`, `awaiting-merge`, `policy`, human `merge_approval` (the human listens to the audio first), `merge_loop`, `done`, `clean`. Routing: `pixelhood-audio: { route: audio, flow: game-audio }`. The agents `audio-director` and `audio-producer` (`skill/agents/`) must be copied to `~/.claude/agents` like the `pixel-*` agents. Needs the Rust `audio` route.
- Needs the daemon actions `bug.create` and `gh.issue_close`, and GitHub sub-issues enabled on the repo.

## Benchmark copies (`*-lite-<variant>`)

`game-code-lite-<variant>` and `game-test-code-lite-<variant>` (variants `opus`, `sonnet`, `hydrogen`, `free`)
are copies of `game-code` / `game-test-code` whose pipelines are the single-stage `unity-*-lite-<variant>`
versions: one `executor` stage per pipeline, pinned to a provider and a model tier, to compare which main
agent runs the lane best. Start one with `POST /api/tickets/:key/flow {"flow": "game-code-lite-opus"}`; `routing.yaml`
is untouched. `unity-implement-lite*` is hand-written; the review, fix and test ones and the flows are generated
by `scripts/gen_lite_pipelines.py` (`--check` tells when they are stale): edit the original, then regenerate.
