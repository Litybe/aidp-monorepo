---
id: M-58
kind: lesson
status: active
route: tooling
paths: []
tags:
- deploy
- build
- verification
refs:
- session:8a002c55-a78f-4d7d-9097-370a88b53cda
confidence: 0.7
evidence: 1
created: 2026-11-12T17:24:59Z
updated: 2026-12-07T21:46:12Z
---

# Vérifier qu'un build tourne bien à partir de son commit, pas seulement par l'heure

Comparer l'heure du binaire ou du dist/ avec celle du merge ne prouve pas qu'il vient de ce commit. Pour le front, vérifier que le bundle servi contient la fonctionnalité. Pour le binaire, vérifier la version ou le hash. Pourquoi : une vérification par l'heure seule peut laisser un build périmé en service.
