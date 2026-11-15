---
id: M-94
kind: gotcha
status: active
route: tooling
paths:
- Docs/MapDesign/tools/
tags:
- GH-448
- pycache
- scope
- flow
refs:
- session:114e273d-1f42-4a42-95b7-b3d81bfe97cc
confidence: 0.7
evidence: 1
created: 2026-11-15T18:01:44Z
updated: 2026-11-15T18:01:44Z
---

# Les .pyc de __pycache__ sous Docs/ font échouer les runs GH-448 (écriture hors périmètre)

Une run GH-448 a échoué avec « wrote outside its scope (restored) » sur Docs/MapDesign/tools/__pycache__/r1lint.cpython-312.pyc. Un script Python lancé depuis ce dossier écrit son bytecode dans __pycache__, et le flow le traite comme une écriture hors périmètre. Éviter de lancer ces outils dans le worktree, ou ignorer __pycache__ dans .gitignore (modification non commitée à ce jour).
