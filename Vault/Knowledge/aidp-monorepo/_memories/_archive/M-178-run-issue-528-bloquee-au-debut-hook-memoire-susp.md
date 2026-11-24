---
id: M-178
kind: incident
status: archived
route: tooling
paths:
- src/aidp/crates/aidp-cli/src/commands/memory_hook.rs
tags:
- memory
- run
- blocage
- daemon
refs:
- session:9726a004-7004-426e-a6e4-de3474d55bdf
confidence: 0.5
evidence: 1
created: 2026-11-19T19:16:51Z
updated: 2026-11-24T12:00:00Z
---

# Run issue 528 bloquée au début : hook mémoire suspecté

La run de l'issue 528 restait bloquée au début de la réalisation malgré plusieurs relances. Cause suspectée, non vérifiée : les hooks `aidp memory hook` en attente sur le verrou SQLite. Les hooks de lecture passent encore en accès direct à la base, pas par l'API du daemon.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-181 (cause réelle : taille de memory.db, pas le verrou des hooks).
