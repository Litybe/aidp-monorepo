---
id: M-308
kind: preference
status: active
route: code
paths: []
tags:
- perf
- chunking
- pooling
- map
refs:
- session:53f7cd77-daf6-4ee9-88a4-c0f5c1dae2b2
confidence: 0.9
evidence: 1
created: 2026-12-02T00:57:57Z
updated: 2026-12-02T00:57:57Z
---

# Concevoir pour les petites configurations : ne pas tout charger d'un coup

Ne pas charger toute la map, tous les monstres ni tous les lootables en même temps. Utiliser de l'activation par salle ou par chunk et du pooling. Le jeu doit tourner sur des machines modestes, donc le coût de chargement et d'affichage compte dès maintenant.
