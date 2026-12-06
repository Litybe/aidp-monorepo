---
id: M-409
kind: gotcha
status: archived
route: code
paths:
- Library/BurstCache
tags:
- unity
- burst
- uwt
- dev-drive
refs:
- session:a040079d-256e-40ed-ace1-bec864994e34
confidence: 0.7
evidence: 1
created: 2026-12-04T11:29:46Z
updated: 2026-12-06T18:10:46Z
---

# Library/BurstCache garde des fichiers d'un ancien chemin de projet Unity

Après le déplacement du projet de C:/UNITY_PROJECT/PixelHood vers W:/PixelHood, Library/BurstCache contient encore des fichiers de build de l'ancien chemin. uwt doctor le signale en avertissement. Nettoyer ce cache après un déplacement de projet.
