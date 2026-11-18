---
id: M-141
kind: gotcha
status: active
route: tooling
paths:
- '*.meta'
tags:
- unity
- meta
- guid
refs:
- session:7a36ae5f-9303-48ac-8833-4666a43e3597
confidence: 0.7
evidence: 1
created: 2026-11-17T13:17:28Z
updated: 2026-11-17T13:17:28Z
---

# Copier le projet Unity recrée des .meta avec de nouveaux GUID

Après une copie du projet Unity hors du dépôt, Unity a recréé des .meta avec des identifiants différents (bust_aubin, hud_hunger_full, logo_chaperon). Restaurer les .meta d'origine depuis git avant tout commit, pour éviter de casser les références d'assets.
