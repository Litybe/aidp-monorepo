---
id: M-182
kind: gotcha
status: archived
route: tooling
paths:
- Vault/
tags:
- git
- pull
- merge
- vault
refs:
- session:46f41a32-6a78-4fa3-b950-9c7f78825b53
confidence: 0.7
evidence: 1
created: 2026-11-19T20:11:30Z
updated: 2026-12-06T18:10:46Z
---

# Desk : fast-forward de main impossible si Vault/ a des modifs non commitées

Après merge d'une PR, pull main en local échoue quand D:\AIDP est sur une autre branche avec des fichiers Vault/ modifiés non commités. Le fast-forward reste possible sans conflit si le merge ne touche que src/ ; vérifier git status avant de considérer le pull fait.
