---
id: M-18
kind: lesson
status: superseded
paths: []
tags: []
refs:
- issue:GH-278
- run:20261109-151437-9484
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-09T20:57:12Z
---

# Un .meta Unity créé en copiant celui d'un autre sprite garde son internalIDToNameTable et son spriteID ; vérifier apr...

Quand un .meta de sprite est écrit en copiant un modèle (ex. dialogue_frame), il garde le nom de sous-sprite et le spriteID du modèle, et le Wrap Mode du modèle (Clamp). Unity réécrit au premier import, mais il faut le vérifier : après Reimport, le nom du modèle ne doit plus figurer dans le .meta. Vérifier aussi wrapU/wrapV contre la table de réglages.

**Why:** GH-278 (map_hatch) : la copie de dialogue_frame.png.meta laissait dialogue_frame_0 et wrapU/wrapV = 1 (Clamp) alors que la table demandait Repeat ; l'import réel n'a pas pu être vérifié sans éditeur.

**How to apply:** à chaque .met...
