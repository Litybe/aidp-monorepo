---
id: M-202
kind: gotcha
status: superseded
route: tooling
paths:
- Assets/Prefab/**
- Assets/Data/Beats/**
tags:
- unity
- tests
- git
refs:
- issue:GH-610
- pr:620
- run:20261125-101712-99f4
confidence: 0.75
evidence: 1
created: 2026-11-25T10:54:44Z
updated: 2026-12-13T10:25:39Z
---

# Les suites de tests Unity réécrivent des assets suivis par git

Après les suites complètes, des assets hors PR apparaissent modifiés : contenu réel sur PerrineSilhouette.prefab, perrine.controller et LiberationSans SDF - Fallback.asset ; statut M sans diff sur des assets de beat et Level_1. Contrôler git status après un run, les restaurer, ne pas les commiter.
