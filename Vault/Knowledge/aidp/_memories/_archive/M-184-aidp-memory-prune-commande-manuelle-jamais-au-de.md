---
id: M-184
kind: convention
status: archived
route: code
paths:
- src/aidp/crates/aidp-cli
- src/aidp/crates/aidp-memory
tags:
- memory
- prune
- cli
refs:
- session:a8a8a27d-1315-4323-bb07-128e6dd1c330
confidence: 0.7
evidence: 1
created: 2026-11-20T00:22:21Z
updated: 2026-12-06T18:10:46Z
---

# aidp memory prune : commande manuelle, jamais au demarrage

aidp memory prune [--vacuum] ne doit jamais etre lance a l'ouverture de la base memoire. Elle ne tourne que sur demande explicite. La raison precise n'est pas notee dans le journal ; a verifier avant de la brancher ailleurs.
