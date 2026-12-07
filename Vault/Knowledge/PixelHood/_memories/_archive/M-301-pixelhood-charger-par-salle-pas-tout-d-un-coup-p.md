---
id: M-301
kind: preference
status: superseded
route: code
paths:
- Assets/Scripts/Game/Map/RoomActivation.cs
tags:
- perf
- map
- pooling
- chunking
refs:
- session:53f7cd77-daf6-4ee9-88a4-c0f5c1dae2b2
confidence: 0.9
evidence: 1
created: 2026-12-01T21:10:16Z
updated: 2026-12-01T21:10:16Z
---

# PixelHood : charger par salle, pas tout d'un coup (petites configs)

L'utilisateur veut que le jeu tourne sur de petites configurations. Ne pas charger toute la map, tous les monstres et tous les lootables en même temps : activer par salle et poolером les objets récurrents. Le coût mémoire et par frame doit suivre la salle courante.
