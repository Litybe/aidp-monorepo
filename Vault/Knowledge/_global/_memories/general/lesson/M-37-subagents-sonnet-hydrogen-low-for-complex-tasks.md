---
id: M-37
kind: lesson
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:16Z
updated: 2026-12-12T12:09:51Z
---

# Subagents: Sonnet/Hydrogen low for complex tasks, Haiku/FreeLLM smart for simple ones; parallelize

Complex task (write/fix code and tests, reasoning): Sonnet low or Hydrogen low (Antigravity gemini-4-hydrogen-high). Simple task (read, git, web search, monitoring): Haiku or FreeLLM auto:smart. Never the inherited Opus. Parallelize as much as possible, main session orchestrates.

**Why:** user, 2026-12-06: « sonnet low/Hydrogène low si tâche complexe, haiku ou freellm smart pour les tâches simples ». Replaces « sonnet low uniquement » (2026-11-06).

If the user caps parallelism (token window low), respect the cap and queue the rest. Exception : le stage plan du flow reste sur Opus (M-118).
