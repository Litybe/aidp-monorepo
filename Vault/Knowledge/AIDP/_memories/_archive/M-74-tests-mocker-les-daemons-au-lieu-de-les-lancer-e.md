---
id: M-74
kind: convention
status: superseded
route: code
paths: []
tags:
- tests
- daemons
- mocks
- performance
refs:
- session:68f438ab-28d2-4737-b6d4-58dec41a3645
confidence: 0.8
evidence: 1
created: 2026-11-12T22:16:30Z
updated: 2026-12-12T12:05:50Z
---

# Tests : mocker les daemons au lieu de les lancer et d'attendre de vrais délais

Dans les tests, remplacer les daemons réels par des mocks pour supprimer les attentes réelles, principale source de lenteur et de pics CPU selon l'utilisateur. Les tests qui relisent les fichiers source sont aussi jugés problématiques, mais le remède n'était pas tranché dans la session.
