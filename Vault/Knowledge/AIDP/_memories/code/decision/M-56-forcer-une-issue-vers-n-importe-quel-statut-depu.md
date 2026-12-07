---
id: M-56
kind: decision
status: active
route: code
paths: []
tags:
- board
- forced-move
- flows
refs:
- session:8a002c55-a78f-4d7d-9097-370a88b53cda
confidence: 0.9
evidence: 2
created: 2026-11-12T17:24:53Z
updated: 2026-11-24T12:00:00Z
---

# Forcer une issue vers n'importe quel statut depuis le board

L'utilisateur veut pouvoir forcer manuellement une issue vers n'importe quel statut (ex. A tester -> A merger), depuis le front, en sautant les étapes de validation du flow. Pourquoi : débloquer des issues à la main sans passer par tout le chemin du flow.

Garder cette action accessible depuis l'UI (menu de la carte, cf. M-57), pas seulement via l'API.
