---
id: M-225
kind: gotcha
status: active
route: tooling
paths:
- Assets/**
tags:
- unity-lane
refs:
- issue:GH-681
- pr:759
- run:20261127-210104-5fbc
confidence: 0.9
evidence: 1
created: 2026-11-27T21:34:49Z
updated: 2026-12-06T20:41:34Z
---

# unity_lane verify ne teste que le HEAD commité

La lane fait git fetch du HEAD du checkout source : les fichiers non commités ne sont pas testés et le run reste vert. Committer avant verify et contrôler le champ sha du résultat.
