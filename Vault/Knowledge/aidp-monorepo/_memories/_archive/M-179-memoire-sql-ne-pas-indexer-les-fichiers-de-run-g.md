---
id: M-179
kind: decision
status: superseded
route: tooling
paths:
- gateway/memory/memory.db
tags:
- memory
- sqlite
- vecteurs
- perf
refs:
- session:9726a004-7004-426e-a6e4-de3474d55bdf
confidence: 0.9
evidence: 1
created: 2026-11-19T19:52:54Z
updated: 2026-12-12T12:06:04Z
---

# Memoire SQL : ne pas indexer les fichiers de run, garder seulement l'essentiel et des liens vers le disque

Les fichiers de run du vault (json, yaml, md de stages, worktrees) ne doivent pas etre chunkes ni vectorises dans memory.db. La base SQL ne garde que les infos importantes et des liens vers les fichiers sur disque, pour ne charger que ce qui est necessaire. Pourquoi : PixelHood/run representait 102 095 chunks sur 116 793 et faisait grossir la base a 588 Mo, ce qui ralentissait les hooks et le daemon.
