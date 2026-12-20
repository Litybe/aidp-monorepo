---
id: M-407
kind: decision
status: active
route: tooling
paths:
- src/aidp-launcher/src/config.rs
- src/aidp/crates/aidp-gateway/src/worktrees.rs
- unity-workflow.json
- unity_lane.py
tags:
- dev-drive
- worktree
- cache
- unity
- uwt
- golden
- lanes
- projet
- blocage
- migration
refs:
- session:a040079d-256e-40ed-ace1-bec864994e34
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 4
supersedes: M-410
created: 2026-12-04T11:29:45Z
updated: 2026-12-20T13:46:29Z
---

# Dev Drive W: obligatoire pour AIDP et Unity

Placer worktrees, caches et builds AIDP/Unity sur le Dev Drive W: (checkout W:/PixelHood, lanes W:/wt/PixelHood/lane-{dev,bug,test}). Un projet Unity par lane. Après un pull/merge sur main, régénérer le golden uwt (~26 s).
