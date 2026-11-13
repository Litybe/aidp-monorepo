---
id: M-15
kind: lesson
status: active
route: art
paths: []
tags: []
refs:
- issue:GH-274
- run:20261109-151142-aad0
- issue:GH-276
- run:20261109-151059-53a4
- issue:GH-278
- run:20261109-151437-9484
confidence: 0.7
evidence: 3
supersedes: M-17
created: 2026-11-09T20:05:05Z
updated: 2026-11-10T07:34:26Z
---

# unity_meta.py clone un .meta modèle copie aussi internalIDToNameTable (nom de sprite du modèle) : vérifier et nettoye...

Quand unity_meta.py génère un .meta depuis un modèle (ex. dialogue_frame.png.meta), la table internalIDToNameTable du modèle est recopiée : le nouvel asset porte un nom de sprite étranger (dialogue_frame_0). Unity devrait la régénérer au premier import, mais c'est non vérifié sans Unity. À faire : après génération, contrôler spriteMode, spritePixelsToUnits, filterMode, textureCompression, spritePivot et vider ou remplacer internalIDToNameTable.

**Why:** GH-274 (map_icon_lock_a1) : le .png.meta généré contient dialogue_frame_0 ; CA-6 reste reporté faute d'import Unity.
**How to apply:** ava...
