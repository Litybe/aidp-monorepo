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
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-10T07:34:27Z
---

# UnityEngine.TestTools.Constraints.Is

Is.Not.AllocatingGCMemory() ne compile qu avec using Is = UnityEngine.TestTools.Constraints.Is; sinon CS1061 sur ConstraintExpression de NUnit.
Evidence: AttackTokenTests.cs:262 (GH-321)
