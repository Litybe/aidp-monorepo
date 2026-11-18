---
id: M-135
kind: lesson
status: active
route: code
paths: []
tags:
- unity
- playmode
- editmode
- tests
refs:
- session:7a36ae5f-9303-48ac-8833-4666a43e3597
confidence: 0.7
evidence: 1
created: 2026-11-17T00:31:37Z
updated: 2026-11-17T00:31:37Z
---

# Tests EditMode verts ne suffisent pas pour valider du gameplay Unity

Les tests EditMode passaient avant fusion des PR #483-#485, mais personne n'a joué ces changements en Play Mode. Pour du comportement ennemis/combat/états joueur, lancer aussi un test PlayMode ou une session de jeu avant de considérer le travail validé.
