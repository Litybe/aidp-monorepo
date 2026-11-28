# Approvals policy

`aidp` reads the approvals policy of a repository, `.claude/approvals.yml`, and decides from it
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
| `found`, `path` | Whether the default branch holds a policy file, and which one. |
| `head_sha` | The head commit the decision is about. |
| `error` | Why the policy file was refused. Nothing is approved then. |
| `mode` | `enforce`, or `observe` when the file or a rule that applies is in observe mode. |
| `check` | `pass`, `waiting` (a seat is empty) or `fail` (a rule blocks, or a condition has no answer). |
| `claude_approves` | What an enforced policy decides. |
| `auto_merge` | `claude_approves` under an enforced policy. The only field that authorizes a merge. |
| `title` | The check title, as Claude Approvals words it. |
| `rules`, `seats` | What each rule did and how far each seat set is filled. |
| `uncovered`, `protected` | Changed files no rule covers, and protected files the pull request changes. |

`auto_merge` is true only when all of this holds:

- the policy file of the **default branch** parses (a pull request never brings its own policy);
- no rule that applies is in observe mode;
- every rule that applies says `claude: approves`, after its overrides;
- every seat is filled, and every changed file is covered by a rule with a verdict;
- the pull request changes no protected file: a policy file, `.claude/classifiers/**`, `REVIEW.md`,
  `.gitmodules`, `.gitattributes`, a `CODEOWNERS`.

A policy file that cannot be read (anything but a 404) fails the command instead of deciding.

## What is read from the file

Every key of the reference is accepted, and an unknown key refuses the file. What `aidp` evaluates:

| Key | Evaluated |
|---|---|
| `version`, `mode` (file and rule), `rules`, `locals`, `use` | Yes. |
| `purpose`, `paths` (`*`, `**`, `?`, `[ab]`, `{a,b}`, `!pattern`) | Yes. |
| `if`, `override` | Yes: the facts below, `AND`, `OR`, parentheses, `ANY` and `ALL`. |
| `verdict.claude`, `verdict.seats` | Yes. |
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

## Classifiers

A classifier is an answer the caller gives; `aidp` runs none by itself.

- `claude/code_review` is `pass` or `fail`, given with `--code-review`. In a flow it is the verdict
  of the review step of the run: `done` is `pass`, `need-fix` is `fail`. With `--reviewed-sha`, the
  answer counts only when that commit is the head of the pull request.
- Any other name is given with `--classifier NAME=VALUE`. `claude/diff` is ordered
  (`trivial`, `same_intent`, `different`); a numeric answer compares as a number.

A classifier with no answer has no result: in a rule's `if` the check fails, in an `override` the
reading stops there and the rule's own verdict applies.

## In a flow

The `approvals.check` action runs the command on the run's pull request. `gh.merge` into the default
branch is authorized by an approved `human` step, or by an `approvals.check` step that ended `done`
with `auto_merge: true`. See [flows.md](flows.md#approvals-policy).

Limits a pull request must stay under: 100 commits (past it the authors are not all known) and
2,000 changed files. The command fails past them.
