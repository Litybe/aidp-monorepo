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
refs:
- issue:GH-237
- run:20261107-233346-8994
- session:0ed3961d-1071-48c5-abaf-1bda9bd55f3d
confidence: 0.7
evidence: 2
supersedes: M-339
created: 2026-11-09T20:05:04Z
updated: 2026-12-13T20:46:45Z
---

# Unity lit W:/PixelHood (main), pas le worktree

Unity (MCP et éditeur interactif) lit le checkout principal W:/PixelHood (main), pas le worktree W:/wt/... : GetProjectRoot renvoie W:/PixelHood pendant les runs worktree, donc le compile gate C1 ne voit pas les edits du worktree. Les changements mergés n'apparaissent dans l'éditeur qu'après un pull de main dans W:/PixelHood. Vérifier GetProjectRoot avant de compter sur C1.
