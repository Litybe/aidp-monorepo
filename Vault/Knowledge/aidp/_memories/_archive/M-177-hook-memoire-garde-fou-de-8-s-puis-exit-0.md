---
id: M-177
kind: decision
status: archived
route: tooling
paths:
- src/aidp/crates/aidp-cli/src/commands/memory_hook.rs
- src/aidp/crates/aidp-cli/src/constants/memory_hook.rs
tags:
- memory
- hook
- latence
- sqlite
refs:
- session:9726a004-7004-426e-a6e4-de3474d55bdf
confidence: 0.7
evidence: 1
created: 2026-11-19T19:16:51Z
updated: 2026-12-06T18:10:46Z
---

# Hook mémoire : garde-fou de 8 s puis exit(0)

Le hook `aidp memory hook` lance un thread qui fait exit(0) après HOOK_DEADLINE_SECS (8 s). Si le verrou SQLite bloque, la session repart sans contexte au lieu de geler. Les hooks dans settings.json ont aussi un timeout de 10 s. Build vérifié, effet sur la latence non mesuré.
