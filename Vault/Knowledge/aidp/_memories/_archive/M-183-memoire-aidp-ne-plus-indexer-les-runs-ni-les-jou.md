---
id: M-183
kind: decision
status: archived
route: code
paths:
- src/aidp/crates/aidp-memory/src/store.rs
- src/aidp/crates/aidp-cli/src/commands/memory_hook.rs
- src/aidp/docs/memory.md
tags:
- memory
- index
- fts
- vectors
refs:
- session:a8a8a27d-1315-4323-bb07-128e6dd1c330
confidence: 0.9
evidence: 1
created: 2026-11-20T00:22:19Z
updated: 2026-12-06T18:10:46Z
---

# Memoire AIDP : ne plus indexer les runs ni les journaux _journal

La source run est supprimee. Pipelines/ n'est plus parcouru, ni en fin de run, ni au rattrapage des 200 derniers runs au demarrage du daemon. --source run reste accepte mais est ignore avec un avertissement. Les _journal ne sont plus indexes ; la distillation les lit sur disque. Vecteurs inchanges pour code, bible, doc, ticket, knowledge et memoires. Pourquoi : alleger la base SQL et vectorielle.
