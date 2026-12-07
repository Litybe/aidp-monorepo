---
id: M-412
kind: gotcha
status: active
route: tooling
paths: []
tags:
- aidp
- labels
- flow
- game-code
refs:
- session:1de10598-ce52-40f7-a266-6b117014a941
confidence: 0.7
evidence: 1
created: 2026-12-04T15:03:43Z
updated: 2026-12-06T20:41:34Z
---

# Label aidp:ready relance game-code depuis l'implementation

Remettre aidp:ready sur une issue bloquee relance le flow game-code depuis l'implementation, meme si le code et la review sont deja faits. Pour ne reprendre que les tests, utiliser le label aidp:to-test (flow game-test-code).
