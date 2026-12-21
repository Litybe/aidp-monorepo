---
id: M-20
kind: lesson
status: active
route: code
paths: []
tags: []
refs:
- issue:GH-321
- run:20261109-173201-7a10
- run:20261109-182846-ec70
confidence: 0.7
evidence: 2
supersedes: M-21
created: 2026-11-09T20:05:05Z
updated: 2026-12-20T13:46:30Z
---

# Test GC : using Is= et GC.GetAllocatedBytesForCurrentThread

Pour Is.Not.AllocatingGCMemory(), importer using Is = UnityEngine.TestTools.Constraints.Is; (CS1061 sinon). Face aux faux positifs Editor, mesurer avec GC.GetAllocatedBytesForCurrentThread après échauffement (boucle 1000 appels, Action void).
