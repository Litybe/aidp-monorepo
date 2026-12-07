---
id: M-310
kind: decision
status: active
route: code
paths:
- Assets/Scripts/Game/Map/RoomActivation.cs
tags:
- perf
- pooling
- loot
- room-activation
refs:
- session:53f7cd77-daf6-4ee9-88a4-c0f5c1dae2b2
confidence: 0.7
evidence: 1
created: 2026-12-02T00:57:57Z
updated: 2026-12-06T20:41:34Z
---

# Activation par salle et pooling des loots pour la perf

Les ennemis, le rendu et les popups ont été allégés. Les pièces d'or et les yeux lâchés par les ennemis sont poolés. Les salles hors du joueur sont désactivées (RoomActivation), et les colliders de tuiles vides ont été retirés. Ces choix visent la fluidité sur machines modestes.
