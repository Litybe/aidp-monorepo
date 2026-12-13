---
id: M-27
kind: lesson
status: superseded
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:11Z
updated: 2026-12-12T10:27:52Z
---

# Pixel art assets must be generated with Pixellab first; Aseprite hand work is cleanup only

For every pixel art sprite, icon or animation, use Pixellab first (MCP `mcp__pixellab__*`). The user set this rule on 2026-11-06.

**Why:** the user wants Pixellab output as the base of every asset. A pipeline that drew assets by hand in Aseprite would skip it.

**How to apply:** child pipeline prompts and `run-pixelart-pipeline.md` (section Rules) state it. Aseprite is used only to clean up a Pixellab output. If Pixellab is blocked (no generations left, errors), report `blocked`; never redraw the asset by hand. Related: [[issue-queue-autonomy]].
