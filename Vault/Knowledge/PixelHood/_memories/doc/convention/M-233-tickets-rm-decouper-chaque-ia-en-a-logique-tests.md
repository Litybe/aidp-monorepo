---
id: M-233
kind: convention
status: proposed
route: doc
paths: []
tags:
- roadmap
- tickets
- PixelHood
refs:
- session:26c58d2b-5fe9-5869-9ae9-88d0f5e51c91
confidence: 0.5
evidence: 1
created: 2026-11-29T19:44:27Z
updated: 2026-11-29T19:44:27Z
---

# Tickets RM : découper chaque IA en A (logique/tests) et B (Unity/prefab)

Pour les tickets de roadmap, séparer chaque IA en deux tickets : A pour la logique de décision, les réglages et les tests EditMode ; B pour le composant Unity, le prefab, les sondes de test et l'éventuelle entité LDtk, avec B dépendant de A. Raison : une seule PR par IA dépasserait probablement la limite de 8 fichiers. Valider le découpage avant de rédiger les tickets.
