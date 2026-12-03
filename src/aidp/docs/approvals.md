# Approvals policy

`aidp` reads the approvals policy of a repository, `.aidp/approvals.yml` (or the legacy
`.claude/approvals.yml`, still read), and decides from it
whether a flow may merge a pull request without a person. The file format is the one of Claude
Approvals ([policy reference](https://code.claude.com/docs/en/approvals-policy)); `aidp` is the
evaluator, so the policy works without the hosted product.

Two parts:

- `aidp-flows/src/policy/` (pure): `parse_policy` reads the file, `evaluate` decides from the
  facts of a pull request. `aidp-flows/src/approval.rs` turns a decision into a merge authorization.
- `aidp-integrations/src/pr_policy.rs`: gathers the facts and the policy file through `gh`.

## The decision

```bash
aidp gh pr-policy <pr> [--repo owner/name] [--code-review pass|fail] [--reviewed-sha SHA] [--classifier NAME=VALUE]...
```

The command is a read. It exits 0 whatever the decision and prints:

| Field | Meaning |
|---|---|
| `found`, `path` | Whether the default branch holds a policy file, and which one. `.aidp/approvals.yml` and `.aidp/approvals.yaml` are read first, then `.claude/approvals.yml` and `.claude/approvals.yaml`; when a neutral file exists it shadows the legacy location, which is then not read. A read error other than a 404 on a probe refuses the decision (no fallback). |
| `head_sha` | The head commit the decision is about. |
| `error` | Why the policy file was refused. Nothing is approved then. |
| `mode` | `enforce`, or `observe` when the file or a rule that applies is in observe mode. |
| `check` | `pass`, `waiting` (a seat is empty) or `fail` (a rule blocks, or a condition has no answer). |
| `ai_reviewer_approves` | What an enforced policy decides. `claude_approves` carries the same value, kept for existing readers. |
| `auto_merge` | `ai_reviewer_approves` under an enforced policy. The only field that authorizes a merge. |
| `title` | The check title, as Claude Approvals words it: `Approved by <reviewer name>`. |
| `rules`, `seats` | What each rule did and how far each seat set is filled. A rule carries its verdict as `ai_review`, and as `claude` with the same value. |
| `uncovered`, `protected` | Changed files no rule covers, and protected files the pull request changes. |

`auto_merge` is true only when all of this holds:

- the policy file of the **default branch** parses (a pull request never brings its own policy);
- no rule that applies is in observe mode;
- every rule that applies says `ai_review: approves` (or the legacy `claude: approves`), after its overrides;
- every seat is filled, and every changed file is covered by a rule with a verdict;
- the pull request changes no protected file: a policy file, `.aidp/classifiers/**`, `.claude/classifiers/**`, `REVIEW.md`,
  `.gitmodules`, `.gitattributes`, a `CODEOWNERS`.

A policy file that cannot be read (anything but a 404) fails the command instead of deciding.

## What is read from the file

Every key of the reference is accepted, and an unknown key refuses the file. What `aidp` evaluates:

| Key | Evaluated |
|---|---|
| `version`, `mode` (file and rule), `rules`, `locals`, `use` | Yes. |
| `purpose`, `paths` (`*`, `**`, `?`, `[ab]`, `{a,b}`, `!pattern`) | Yes. |
| `if`, `override` | Yes: the facts below, `AND`, `OR`, parentheses, `ANY` and `ALL`. |
| `verdict.ai_review`, `verdict.seats` | Yes. `claude` is the legacy spelling of `ai_review`, accepted forever with the same values and rules (`seats` is refused beside `blocks`); writing both in one verdict refuses the file. |
| `verdict.max_age`, `reuse`, `findings`, `advisory`, `run` | Accepted, not applied: a decision is computed afresh from the live pull request each time. |
| `nested` | Accepted. Only the policy file at the repository root is read. |

Facts: `pr/files_changed`, `pr/files_added`, `pr/files_removed`, `pr/diff_lines`,
`rule/files_changed`, `rule/files_added`, `rule/files_removed`, `pr/authors`, `pr/opened_by`,
`pr/approved_by`, `pr/base`. A renamed file counts as the removal of its old path and the addition
of its new one. An approval counts when it is on the head commit and comes from an account that can
push.

Seats: the approvers a set admits fill it, and one author it admits fills one seat without
approving. A team (`org/team`) names nobody: team membership is not read, so a seat that only a
team can fill stays empty.

## The AI reviewer

The AI reviewer is declared in the policy file itself, so the decision depends only on the file
of the default branch (a protected path), never on the machine that runs `aidp`. The top-level
`ai_reviewer` block is optional; absent, the reviewer is the historical one:

```yaml
ai_reviewer:
  logins: ["claude"]
  name: Claude
  code_review_check: claude/code_review
  diff_check: claude/diff
```

- `logins` (required in the block, non-empty): the accounts that are the reviewer. A login is read
  like an account login: a `[bot]` suffix is dropped, case is ignored, duplicates are merged. They
  never fill a `humans` seat. `bot:<login>` in a people list names the reviewer for every configured
  login; with another login, `bot:claude` is a plain bot named `claude` and no longer the reviewer.
- `name`: used in the titles, `Approved by <name>` and `Passed; no approval from <name>`.
- `code_review_check`: the classifier `--code-review` answers. `diff_check`: the classifier ordered
  `trivial`, `same_intent`, `different`. A policy names them in its `if`, so rename them there too.

Any problem in the block (unknown key, missing or empty `logins`, an empty or non-text value, a
block that is not a map) refuses the whole policy like any other invalid policy: `check` is `fail`,
`error` names the key, nothing merges. A policy file that does not change the reviewer needs no
block. The paths of both spellings, `.aidp/approvals.y*ml` and `.claude/approvals.y*ml` at any depth
and `.aidp/classifiers/**` and `.claude/classifiers/**`, are always protected: a pull request that
touches one needs a human.

## Classifiers

A classifier is an answer the caller gives; `aidp` runs none by itself.

- `claude/code_review` (the `code_review_check` of the reviewer) is `pass` or `fail`, given with `--code-review`. In a flow it is the verdict
  of the review step of the run: `done` is `pass`, `need-fix` is `fail`. With `--reviewed-sha`, the
  answer counts only when that commit is the head of the pull request.
- Any other name is given with `--classifier NAME=VALUE`. `claude/diff` (`diff_check`) is ordered
  (`trivial`, `same_intent`, `different`); a numeric answer compares as a number.

A classifier with no answer has no result: in a rule's `if` the check fails, in an `override` the
reading stops there and the rule's own verdict applies.

## decisions

Optional top-level key: the decision table of `review.decide`, a flat map `"<category>.<severity>"` to `fix`, `ask` or `accept`.

```yaml
decisions:
  format.bloquant: fix
  drawing.majeur: accept
  spec.majeur: ask
```

Any other value refuses the whole file (`decisions.<cell>: the value is one of fix, ask, accept`). A file without `decisions` stays valid. The section does not change the pull request verdict. `aidp gh pr-policy` prints it as `decisions` (empty when absent or when the file is refused). `review.decide` answers `ask` when there is no policy file, the file is refused, `decisions` is absent, a cell is missing or the read fails. The file is a protected file: a pull request that changes the table never auto-merges.

## In a flow

The `approvals.check` action runs the command on the run's pull request. `gh.merge` into the default
branch is authorized by an approved `human` step, or by an `approvals.check` step that ended `done`
with `auto_merge: true`. See [flows.md](flows.md#approvals-policy).

Limits a pull request must stay under: 100 commits (past it the authors are not all known) and
2,000 changed files. The command fails past them.
