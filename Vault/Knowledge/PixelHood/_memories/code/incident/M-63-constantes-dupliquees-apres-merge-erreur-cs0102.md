---
id: M-63
kind: incident
status: active
route: code
paths: []
tags:
- unity
- playtest
- CS0102
- merge
refs:
- session:90f4613d-491a-424b-8865-c6071f738215
confidence: 0.7
evidence: 1
created: 2026-11-12T17:27:04Z
updated: 2026-11-12T17:27:04Z
---

# Constantes dupliquées après merge : erreur CS0102 sur main

Deux branches ont ajouté les mêmes constantes dans PlaytestNames ; après merge, main ne compilait plus (CS0102). Lors d'un merge touchant ces constantes, chercher les doublons avant de pousser et recompiler.
