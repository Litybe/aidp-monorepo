---
id: M-339
kind: gotcha
status: superseded
route: code
paths:
- C:\UNITY_PROJECT\PixelHood
tags:
- unity
- git
- workflow
refs:
- session:0ed3961d-1071-48c5-abaf-1bda9bd55f3d
confidence: 0.7
evidence: 1
created: 2026-12-02T19:27:43Z
updated: 2026-12-13T20:46:45Z
---

# Unity lit W:/PixelHood, pas le worktree

Les changements mergés dans main ne sont visibles dans l'éditeur Unity interactif qu'après un pull de main dans W:/PixelHood. Le travail fait dans un worktree (W:/wt/...) n'y apparaît pas tant que ce pull n'est pas fait.
