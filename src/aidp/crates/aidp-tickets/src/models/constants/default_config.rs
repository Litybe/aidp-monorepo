/// The commented `config.yaml` written into a vault that has none.
pub const DEFAULT_CONFIG_YAML: &str = r#"# aidp ticket dispatcher configuration (vision §8). Edited by hand, read on
# every tick; a missing or partial file behaves exactly like the defaults
# shown here.

dispatcher:
  slots: 3                      # dev lane: flows (worktrees) running at once, across every service
  test_slots: 1                 # test lane: test flows at once per project (main checkout, Unity editor)
  bug_slots: 1                  # bug lane: bug tickets at once, beside the dev lane (never a dev slot)
  tick_seconds: 60
  permission_mode: bypass        # ask | accept_edits | plan | auto | bypass | deny_unlisted
  model: claude-sonnet-5
  auto_approve_gates: [pr]      # "*" approves every gate; anything else blocks the ticket (blocked: gate:<stage>)
  max_attempts: 2
  gate_timeout_hours: 12
  paused: false
  launch: session               # session | flow: how a queued ticket is launched
  night:                        # heavy (opus) runs only in the night window
    enabled: false
    start: "22:00"              # local time
    end: "07:00"
    heavy_after_reset: true     # ...and only just after a 5h window reset
    heavy_window_minutes: 30
  # stop_at_7d_percent: 85      # no launch once the 7-day window reaches 85 %
  max_worktrees_per_project: 3  # tickets of one project that may hold a worktree at once
  worktree_copy:                # untracked files copied into each new worktree
    - ".claude/settings.local.json"
    - ".aidp/*.json"

budget:
  max_utilization_5h: 0.80
  max_utilization_7d: 0.90
  reserve_per_run_5h: 0.10       # estimated cost of one dev run on the 5h window
  reserve_per_run_7d: 0.02
  unknown_policy: conservative   # no snapshot yet: run one session at a time
  learn: true                    # refine the reserve from observed deltas
  rate_limit_patterns:           # substrings that mark a session killed by the usage limit
    - "rate limit"
    - "usage limit"
    - "hit your limit"
    - "429"
    - "rate_limit"
  per_ticket:                    # token ceiling of one ticket (3M, 500k or a number)
    code: 3M
    art: 1.5M
    map: 2M
    doc: 0.5M
    audio: 1M
    default: 2M
  pixellab:
    min_reserve: 0               # no art launch below this balance (0 = off)
    per_ticket: 10               # generations one ticket may use

local:
  key_prefix: LOC
  archive_after_days: 30         # done/cancelled moved to <service>/archive/

github:                          # GitHub issues as the ticket source (aidp ticket sync)
  repos: []                      # e.g. [Litybe/PixelHood] or [{ repo: Litybe/PixelHood, service: PixelHood, key_prefix: GH }]
  sync_minutes: 10               # daemon sync rhythm; 0 = only the manual sync
  limit: 200                     # open issues read per repository and sync
  native_dependencies: true      # also read GitHub's blocked_by dependencies (one call per issue)
  ready_required: true           # a complete issue waits for aidp:ready (blocked: not-ready)
  label_prefix: "aidp:"          # state label family: one label at a time on an issue
  status_labels:                 # ticket status (or blocked:<reason>) -> state label
    todo: "aidp:ready"
    queued: "aidp:queued"
    in-progress: "aidp:in-progress"
    in-review: "aidp:awaiting-merge"
    done: "aidp:done"
    blocked: "aidp:blocked"
    "blocked:needs-refine": "aidp:triage"
    "blocked:needs-routing": "aidp:triage"
    "blocked:skip": "aidp:skip"
  phase_labels:                  # set by a flow while the ticket stays in-progress
    - "aidp:review"
    - "aidp:fixing"
    - "aidp:to-test"
    - "aidp:testing"

doctor:                          # investigates a failed, escalated or stuck flow by itself
  enabled: true
  stuck_minutes: 10              # a running step with no live run for this long is stuck
  max_attempts_per_ticket: 2     # investigations per ticket over 24 h
  # harness_ticket: GH-1          # issue under which bugs shared by several tickets are raised

# Model policy, applied when a pipeline is compiled (CLI override, then this, then the template).
# models:
#   code: { report: low, review: medium }
#   art: { review: medium }
"#;
