---
id: M-181
kind: incident
status: archived
route: tooling
paths:
- gateway/memory/memory.db
tags:
- incident
- gh-528
- memory
refs:
- session:9726a004-7004-426e-a6e4-de3474d55bdf
confidence: 0.7
evidence: 1
created: 2026-11-19T19:52:55Z
updated: 2026-12-06T18:10:46Z
---

# Run GH-528 bloquee sur prepare : memory.db trop grosse, hooks et daemon ralentis

Symptome : la run GH-528 restait bloquee au debut du stage prepare, avec 'database is locked', un daemon a 1,4 Go et des hooks 'aidp memory hook' lents. Cause observee : memory.db (588 Mo) contenait 116 793 chunks, dont 102 095 venaient de PixelHood/run. Contournement : tuer les hooks et les daemons avant de relancer la run a la main.
