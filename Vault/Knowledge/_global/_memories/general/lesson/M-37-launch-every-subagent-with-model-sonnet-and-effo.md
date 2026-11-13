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
updated: 2026-11-09T22:21:16Z
---

# Launch every subagent with model sonnet and effort low; parallelize as much as possible

Every subagent I spawn uses `model: sonnet` and `effort: low`, never the inherited Opus. The user also wants work split across as many parallel subagents as possible, with the main session orchestrating.

**Why:** the user said « les sub agent lance les en sonnet low uniquement » (2026-11-06) to save tokens and usage windows, and « parralélise le plus possible les taches, tu peux lancer autant de sub agent que tu veux ».

When the user's token window runs low they cap it (2026-11-06: « 4 agents en parallèle » with 10 % left until 21 h): respect the cap, queue the rest, start the next one as...
