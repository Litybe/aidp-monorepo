---
id: M-2
kind: fact
status: active
route: tooling
paths:
- C:\UNITY_PROJECT\PixelHood
tags:
- unity
- git
- workflow
- worktree
- test-lane
- testing
refs:
- issue:GH-237
- run:20261107-233346-8994
- session:0ed3961d-1071-48c5-abaf-1bda9bd55f3d
- session:1102f5fa-9015-415a-9038-82bd86233210
confidence: 0.9
evidence: 4
supersedes: M-339
created: 2026-11-09T20:05:04Z
updated: 2026-12-20T13:46:30Z
---

# Checkouts Unity : W:/PixelHood vs lane-test

Unity/MCP lit le checkout principal W:/PixelHood (main), pas un worktree. Le flow de test tourne dans W:/wt/PixelHood/lane-test (testCheckout). Avant un test Unity, basculer le dépôt ouvert dans Unity sur le commit testé.
