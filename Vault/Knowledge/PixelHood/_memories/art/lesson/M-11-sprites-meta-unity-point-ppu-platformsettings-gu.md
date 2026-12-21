---
id: M-11
kind: lesson
status: active
route: art
paths:
- '*.meta'
tags:
- prefab
- meta
- unity
- guid
- sprite
- aseprite
refs:
- issue:GH-267
- run:20261109-140819-90ec
- session:009a4450-8369-47c8-b02e-e1f15f3eca2c
- session:7a36ae5f-9303-48ac-8833-4666a43e3597
- session:31308abc-e27b-459a-8c7c-386a9181625b
- issue:GH-255
- run:20261109-142550-3a30
- issue:GH-263
- run:20261109-170614-81e4
- issue:GH-269
- run:20261109-155214-fbe4
- issue:GH-274
- run:20261109-151142-aad0
- issue:GH-276
- run:20261109-151059-53a4
- issue:GH-278
- run:20261109-151437-9484
confidence: 0.9
evidence: 10
supersedes: M-357
created: 2026-11-09T20:05:05Z
updated: 2026-12-20T13:46:29Z
---

# Sprites .meta Unity : Point, PPU, platformSettings, GUID

Après import/changement sprite, vérifier .meta : filterMode 0 (Point), PPU, mipmaps off, compression None, pivot, rects, préfabs. Compléter platformSettings Android/iOS. Vider internalIDToNameTable cloné. Sans Unity, lire par regex. Retirer Hidden Windows pour éditer ; restaurer si GUID changés.
