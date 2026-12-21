---
id: M-184
kind: convention
status: active
route: code
paths:
- src/aidp/crates/aidp-cli
- src/aidp/crates/aidp-memory
- src/aidp/crates/aidp-memory/src/store.rs
- gateway/memory/memory.db
tags:
- memory
- prune
- cli
- sqlite
- backup
- process
refs:
- session:a8a8a27d-1315-4323-bb07-128e6dd1c330
- session:9726a004-7004-426e-a6e4-de3474d55bdf
confidence: 0.9
evidence: 3
supersedes: M-186
created: 2026-11-20T00:22:21Z
updated: 2026-12-20T13:46:29Z
---

# Purge memory.db : manuelle, analysée et sauvegardée

Ne jamais lancer aidp memory prune [--vacuum] au démarrage. Avant toute purge ou VACUUM : analyser la cause de la taille en lecture seule, puis créer une copie datée memory.db.bak-AAAA-MM-JJ. Supprimer la copie après vérification.
