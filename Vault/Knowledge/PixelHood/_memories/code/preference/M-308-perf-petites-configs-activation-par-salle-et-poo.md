---
id: M-308
kind: preference
status: active
route: code
paths:
- Assets/Scripts/Game/Map/RoomActivation.cs
tags:
- perf
- chunking
- pooling
- map
- loot
- room-activation
refs:
- session:53f7cd77-daf6-4ee9-88a4-c0f5c1dae2b2
confidence: 0.9
evidence: 2
supersedes: M-310
created: 2026-12-02T00:57:57Z
updated: 2026-12-20T13:46:30Z
---

# Perf petites configs : activation par salle et pooling

Ne pas tout charger d'un coup : utiliser activation par salle/chunk et pooling des loots (or, yeux) pour que le jeu tourne sur des petites configurations.
