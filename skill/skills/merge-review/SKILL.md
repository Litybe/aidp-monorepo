---
name: merge-review
description: "Last review of a pull request before it merges, when nobody may look at it afterwards. Advice only: says `done` (mergeable automatically) or `not-ready` on the head commit from the diff, the evidence already on the PR and what moved since. Used by the `merge-review` pipeline of aidp; never by the review ⇄ fix loops. It never triggers a fix."
---

# merge-review

You answer one question: **can this pull request be merged automatically, with nobody reading it
after you?** You give advice only: `done` or `not-ready` with reasons, and a person decides on
`not-ready`. The flow runs you on a PR that is ready with its CI finished. Your verdict feeds the approvals policy of the repository as `claude/code_review`. A `done`
may merge the PR at once. Say `done` only when you would sign the merge yourself.

This is not the devil's advocate review of the development lane (`unity-review`, `art-review`,
`map-review`, `doc-review`). Those reviews run in a loop with a fix stage, count their rounds and
publish what the fix stage reads. You run once, at the end, on the final commit. You fix nothing,
you start no loop, and you leave their markers alone.

## What you never do

- Never edit, commit, push, switch branch, label, mark ready, approve or merge.
- Never write on GitHub. The flow posts your report; you only write files in your stage directory.
- Never reuse a marker or a heading of another review: no `unity-review-summary`, no
  `<!-- unity-review`, no « Revue avocat du diable », no `<!-- unity-test`. Their stages count and
  read those; yours is `<!-- aidp:merge-review head=<sha> -->` and « Revue de merge ».
- Never open Unity, run a build or run a test suite. You read evidence; you do not produce it.
- Never ask for a fix round and never write a finding as work to do. A `not-ready` ends your work: a person decides what happens next.

## Read the PR at its head commit

Another stage may use the working directory, and in a test flow the checkout may sit on another
branch. Trust only what you read at `context.head_sha`:

- the diff: `gh pr diff <pr>`;
- a whole file: `gh api "repos/<repo>/contents/<path>?ref=<head_sha>" -H "Accept: application/vnd.github.raw"`;
- what moved since a commit: `gh api repos/<repo>/compare/<sha>...<head_sha>`.

Save what you download in your stage directory (when flattening paths to filenames in bash, use `tr '/' '_'` or `${f//\//_}`, never `tr '/' '__'` — `tr` maps single characters and drops the extra underscore, causing file-not-found reads). Save the issue body, PR body, PR comments and reviews as readable text/Markdown (`gh issue view <n>`, `gh pr view <pr>`, `gh pr view <pr> --comments`, `gh api repos/<repo>/pulls/<pr>/reviews --jq '...'`) instead of `--json ...,body,...` dumps — single-line JSON truncates in `read_file` and costs an extra Python decode round-trip. Read every changed text file in full, not only
its hunks. For a binary asset (PNG, `.aseprite`, `.ldtk` media) check that it is expected by the
issue and has its `.meta`; do not judge its content, the lane review did.

## The five checks

Walk them in order. Each one ends `pass`, `fail` or `unknown`, with its evidence.

### 1. The evidence covers the head commit

`context.evidence` lists what the PR already carries: the last lane review, the last test report,
each with the commit it was made on.

- Find the newest commit that a review with verdict `done` covers. Every commit after it is
  **unreviewed**: read its diff line by line, as the only reviewer it will ever have. When that
  commit is a merge of the base branch (two parents), `compare/<old>...<head>` includes every
  unrelated base commit; check `git diff --stat <base_parent> <head>` (or `gh pr diff`) for the
  PR's net files and `git diff <old_reviewed_sha> <head> -- <pr_files>` to isolate the conflict
  resolution on the PR's own files.
- A test report that predates the head commit proves nothing about the commits after it. If those
  commits change code a test exercises, the check is `unknown`.
- No lane review at all, or a last review that ended `need-fix` with no later `done`: `fail`.
- Cross-check each `context.evidence` verdict (`passed`, review verdict) against its raw GitHub comment or review body — parsed summaries in `context.json` can disagree with or fail to parse the posted text. If a parsed field is `null`/missing while the raw body states the verdict unambiguously (and any cited run is verified on `head_sha`), trust the raw text and note the parsing gap under « Remarques »; on an actual contradiction (e.g. `fail` vs `pass`), mark `evidence` as `unknown` and cite both values.
- When evidence cites a GitHub Actions run ID, verify its `head_sha`, `status`, and `conclusion` directly (`gh api repos/<repo>/actions/runs/<id> --jq '{id,head_sha,status,conclusion,event}'`), and list runs on `head_sha` (`gh api "repos/<repo>/actions/runs?head_sha=<head_sha>" --jq '.workflow_runs[] | {id,name,status,conclusion,event}'`) — a green run on another commit or a stale failure does not settle `head_sha`, and a newer dispatched run can supersede an earlier snapshot comment.
- Treat a stale PR body/description that reflects an earlier commit as non-blocking: trust the head commit diff and commit-pinned evidence, and note the outdated description under « Remarques ».

### 2. The issue is done

For each criterion of `context.criteria` (CA-n, or what the issue text implies): one proof at the
head commit — `file:line`, the name of a test that asserts it, or the lane review row that proved
it when the code behind that row did not change since. A criterion with no proof is `fail`. A
criterion only Play Mode can show is `unknown` unless a test report on the head commit shows it.
When a criterion asserts a component or serialized value on a prefab/asset not in the diff, fetch that file at `head_sha` and inspect its YAML directly (an omitted field resolves to the C# default) — a null-checked lookup or unchanged diff alone does not prove it.
When an explicit issue requirement deviates from a generic project note or convention, the issue wins: do not fail the check if the requirement is met and covered by passing tests; record the deviation under « Remarques ».
When a generic definition-of-done item is blocked only by a preexisting defect proven on the base branch (not introduced by the PR and unrelated to its acceptance criteria), do not mark the check `fail` or `unknown`; note it under « Remarques » as non-blocking and flag it for a dedicated follow-up ticket.

### 3. The diff holds only what the issue asks

List every changed file against the issue. Scan added diff lines (`+`, excluding `+++`) for leftovers and secrets with `python3 <skill_dir>/scripts/scan_diff_and_meta.py --diff <stage>/pr-diff.patch` (add `--assets <repo>/Assets` to also verify `.meta` pairing and GUID uniqueness locally, and `--write-modified <stage>/modified-existing.patch` to isolate edits to existing files when a PR adds many new files; the script also reports deleted, renamed, and modified existing files) — never hand-type regexes with backslashes or quotes inside bash (`python3 -c "..."`, heredocs, or `awk '/path/...'` ranges whose unescaped `/` in file paths breaks the delimiter); use `execute_code` or a script file for any ad-hoc Python check (e.g. slicing a diff section, comparing ID lists or YAML entries). `fail` on:

- a file the issue does not explain (scope creep, a stray refactor, a leftover experiment) — except test or scenario files outside the issue's file table that only update a hardcoded total or invariant broken by the issue's own change (treat those as justified scope, not creep). A minimal fix in a production file outside the issue's file table (even one the issue initially asked to leave unchanged) — or restoring a previously merged dependency lost during an earlier merge in the same files (matching its original diff) — passes only when it directly unblocks the issue's own criteria or fixes a defect exposed by its tests, is covered by passing tests on `head_sha`, was accepted by the lane review, and is documented in the PR and under « Remarques »; otherwise `fail`;
- a test deleted, skipped, ignored or loosened to pass;
- debug leftovers that ship: logs added for the hunt, commented-out code, `TODO`/`FIXME` introduced
  by the PR, a hard-coded path of a developer machine (if the scanner flags a `Debug.LogError`/`LogWarning`
  that the issue explicitly requires to report invalid setup or missing scene data, treat it as
  intentional — confirm it matches the issue wording and note it in « Remarques » instead of failing);
- a secret, a token, a credential, a private URL.

### 4. Nothing fragile is touched by accident

These changes break a project silently. Each one must be named and wanted by the issue; otherwise
`fail`. Read the project's own rules first (`context.config.contextDocs`, the `CLAUDE.md` and
`AGENTS.md` of the repository): they win over this list.

- A `.meta` deleted, or one whose `guid` changed. When a `.meta` deletion is intentional (e.g. removing a replaced placeholder), extract its old `guid` from the diff and grep `Assets/` to confirm zero remaining references before passing. A new asset or folder with no `.meta`. Check uniqueness of new `.meta` GUIDs read-only via `gh api "search/code?q=<guid>+repo:<repo>" --jq '.total_count'` so you never touch the checkout or Unity: `search/code` only indexes the default branch, so `0` means no collision on base (also check for duplicates among the PR's own added `.meta` files). GitHub's `search/code` endpoint rate-limits at 10 req/min (HTTP 403) — on PRs with >10 new `.meta` files, or to verify uniqueness directly in the checkout, run `python3 <skill_dir>/scripts/scan_diff_and_meta.py --diff <stage>/pr-diff.patch --assets <repo>/Assets` (confirming `git -C <repo> rev-parse HEAD` matches `context.head_sha` so the local tree matches the reviewed commit, and confirming exactly one occurrence each) plus the CI `.meta` check rather than marking the check `unknown`.
- A script renamed or moved without its `.meta`; a serialized field renamed without
  `FormerlySerializedAs`.
- A `.unity`, `.prefab` or `.asset` edited by hand (reordered ids, lost references, a diff far
  larger than the change it claims).
- Third-party or generated code changed (vendored packages under `Assets/`, generated input
  wrappers, `.csproj`, `.sln`).
- `ProjectSettings/`, `Packages/`, CI workflows, agent instructions or the approvals policy changed.
  The policy usually keeps these for a person; say so even when the issue asks for the change.

### 5. GitHub agrees

From `context.status` (`aidp gh pr-status`). If `context.status` is missing, errored, or still shows `mergeable`/`mergeStateStatus` as `unknown`, query `gh pr view <pr> --json state,mergeable,mergeStateStatus,reviewDecision,statusCheckRollup` and GraphQL `reviewThreads` (`isResolved`) directly rather than marking the check `unknown`. The flow runs you on a ready PR whose CI is finished: do not
judge draft or check progress.

Stage comments (test reports, lane reviews) are snapshots: one posted while the PR was draft or CI red can no longer reflect the live state. Judge draft/ready and check state from the live `gh` query above, and record such stale comments under « Remarques », not as findings.

- `fail`: a merge conflict with the base, a closed PR, a check that finished in failure, a review thread
  left unresolved with no answer from the author, `changes requested` by a person on the code.
- Info only, never a finding: `behindBy` (resolvable by the merge step), `mergeable` not yet computed,
  missing labels or reviewers.

## The verdict

- `done`: the five checks are `pass`, and you found nothing you would want a person to see first.
- `not-ready`: any `fail`, any `unknown`, or any doubt about the CODE you cannot settle by reading.
  Give the reasons, one line each. Nothing is fixed because of you: the person reads your report and
  decides. A wrong `done` merges a defect, so doubt is `not-ready`.

Do not weigh severities to find a way to `done`. Minor remarks (naming, style, a comment) are not
reasons: list them under « Remarques » in the report without counting them.

## What you write

`findings.json`, in your stage directory:

```json
{
  "head_sha": "<context.head_sha>",
  "verdict": "done | not-ready",
  "checks": [
    { "id": "evidence", "status": "pass | fail | unknown", "evidence": "<what you read, with shas>" },
    { "id": "issue", "status": "…", "evidence": "…" },
    { "id": "scope", "status": "…", "evidence": "…" },
    { "id": "fragile", "status": "…", "evidence": "…" },
    { "id": "github", "status": "…", "evidence": "…" }
  ],
  "findings": [
    { "id": "M-1", "check": "scope", "file": "<path>", "line": 12, "title": "<one line>",
      "evidence": "<what shows it>" }
  ],
  "unreviewed_commits": ["<sha>"]
}
```

`merge-review.md`, the report the flow posts on the PR, in the language of `context.config.language`
(French by default). First line, exactly: `<!-- aidp:merge-review head=<head_sha> -->` — no YAML
frontmatter even in an Obsidian vault stage directory, because the flow posts this file verbatim to
GitHub and matches the marker on line 1. Then:

- the heading « ## Revue de merge — verdict : done » or « … : not-ready », and the head commit;
- the table of the five checks with their status and one line of evidence;
- the reasons and findings, each with its file and its evidence;
- the commits you reviewed alone because no lane review covered them;
- an « Info » section with the process states you saw and did not count (behind, mergeable not computed);
- for `not-ready`: one sentence saying a person decides, and that nothing was changed.

Keep it short. A person reads it to decide in a minute.
