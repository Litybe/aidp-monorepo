---
id: M-186
kind: convention
status: archived
route: tooling
paths:
- src/aidp/crates/aidp-memory/src/store.rs
tags:
- memory
- sqlite
- backup
refs:
- session:a8a8a27d-1315-4323-bb07-128e6dd1c330
confidence: 0.7
evidence: 1
created: 2026-11-20T09:03:35Z
updated: 2026-12-06T18:10:46Z
---

# Copier la base mémoire avant toute purge

Avant une opération destructive sur la base mémoire AIDP (purge, prune, VACUUM), faire une copie datée memory.db.bak-AAAA-MM-JJ. Ne supprimer la copie qu'après avoir contrôlé la base purgée (intégrité, recherche, nombre de mémoires).
