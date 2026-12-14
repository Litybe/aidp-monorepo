---
id: M-304
kind: preference
status: superseded
route: code
paths:
- Assets/Scripts/Game/Map/RoomActivation.cs
tags:
- performance
- map
- pooling
- unity
refs:
- session:53f7cd77-daf6-4ee9-88a4-c0f5c1dae2b2
confidence: 0.9
evidence: 1
created: 2026-12-01T22:07:54Z
updated: 2026-12-13T10:25:39Z
---

# PixelHood : charger la map et les ennemis à la demande, pas tout d'un coup

Ne pas charger toute la map, tous les monstres et tous les lootables en même temps. Utiliser activation par salle/chunk, pooling et coût par frame réduit. Raison : le jeu doit tourner sur des petites configurations, et l'utilisateur veut mettre ces mécanismes en place tout de suite.
