---
id: M-416
kind: decision
status: active
route: tooling
paths: []
tags:
- worktree
- test-lane
refs: []
confidence: 0.7
evidence: 1
created: 2026-12-04T17:33:09Z
updated: 2026-12-04T17:33:09Z
---

# Le flow de test tourne dans W:/wt/PixelHood/lane-test, jamais dans W:/PixelHood

projects.json porte testCheckout=W:/wt/PixelHood/lane-test (aidp gateway projects test-checkout PixelHood <chemin>). Le checkout y est forcé : les fichiers réécrits par l'éditeur Unity ouvert sur W:/PixelHood (LF au lieu de CRLF, .ldtkt.meta, TimeScale 0) ne bloquent plus en dirty-checkout. Cause du blocage GH-821 du 2026-12-04.
