---
id: M-17
kind: lesson
status: superseded
paths: []
tags: []
refs:
- issue:GH-276
- run:20261109-151059-53a4
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-09T20:57:10Z
---

# unity_meta.py copie le bloc internalIDToNameTable du .meta voisin : nom et fileID de sprite restent ceux du modèle ta...

Un .meta généré sans éditeur par unity_meta.py reprend la structure du .meta modèle (ici dialogue_frame) : internalIDToNameTable garde le fileID et le nom de sprite du modèle (dialogue_frame_0) alors que le fichier s'appelle autrement (map_icon_lock_a3). Les réglages d'import (Sprite Single, ppu 16, Point, pivot 0.5) sont corrects, mais le nom de sprite n'est mis à jour qu'à la réimport Unity.

**Why:** GH-276 (run 20261109-151059-53a4), constat minor CA-4/CA-6 : le fileID copié peut casser des références de scène si un sprite est référencé avant la première réimport.

**How to apply:** apr...
