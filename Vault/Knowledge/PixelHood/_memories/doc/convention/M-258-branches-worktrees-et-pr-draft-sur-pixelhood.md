---
id: M-258
kind: convention
status: active
route: doc
paths:
- C:\UNITY_PROJECT\PixelHood
tags:
- git
- pr
- workflow
- worktree
- session
- github
- merge
- ci
- PixelHood
- unity
- checkout
- subagent
- branche
refs:
- session:fd352b7a-91e9-4c85-ae1b-b5c436f0eba0
- session:49be279a-9b4c-453f-afba-6cd04cfe64e0
- session:7ae3f0a8-9296-47c6-9567-e63ee4b0bcb8
- session:1102f5fa-9015-415a-9038-82bd86233210
- session:4be5d652-04f6-4d7c-ba71-ddf567533d06
confidence: 0.7
evidence: 6
supersedes: M-261
created: 2026-11-30T18:06:04Z
updated: 2026-12-20T13:46:29Z
---

# Branches, worktrees et PR draft sur PixelHood

Correctifs playtest : 1 branche + 1 PR draft par sujet, sans issue GitHub. Auto-merge désactivé sur PixelHood : merge manuel après CI verte. Branche ouverte en worktree : passer en HEAD détaché. Avant suppression, arrêter sessions et vérifier push/modifs.
