---
id: M-10
kind: lesson
status: active
route: art
paths: []
tags: []
refs:
- issue:GH-263
- run:20261109-170614-81e4
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:04Z
updated: 2026-11-10T07:34:24Z
---

# Un .meta écrit sans éditeur Unity n'a pas les plateformes Android/iOS dans platformSettings

Les .meta de sprites générés hors Editor (import headless) ne contiennent que la plateforme par défaut : les blocs Android et iOS de platformSettings sont absents. Le test de GH-263 (bust_macaire) l'a relevé en minor sans le corriger. À vérifier dans Unity à l'import, ou à compléter lors de la création du .meta.
**Why:** un import mobile pourrait reprendre des réglages par défaut (compression, filtre) différents de ceux du PC.
**How to apply:** pour tout sprite livré sans Editor, contrôler platformSettings pour Android et iOS avant de clore la tâche.
