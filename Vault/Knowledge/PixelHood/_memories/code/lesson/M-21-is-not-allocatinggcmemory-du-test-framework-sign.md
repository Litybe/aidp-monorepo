---
id: M-21
kind: lesson
status: active
route: code
paths: []
tags: []
refs:
- issue:GH-321
- run:20261109-182846-ec70
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-10T07:34:28Z
---

# Is.Not.AllocatingGCMemory du Test Framework signale des allocations sur un code sans allocation

Dans l'Editor, la contrainte Unity compte l'amorçage du delegate et échoue sur du code qui n'alloue pas. Mesurer avec GC.GetAllocatedBytesForCurrentThread après échauffement (boucle de 1000 appels, attendu 0). Le delegate doit aussi être void (Action), sinon Func est rejeté en TestDelegate.
