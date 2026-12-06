---
id: M-129
kind: convention
status: archived
route: tooling
paths: []
tags:
- flows
- fix
- tests
- unity
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.7
evidence: 1
created: 2026-11-16T21:59:10Z
updated: 2026-12-05T22:16:34Z
---

# Un fix après un test Unity reçoit les échecs du test

Le fix qui suit un test Unity échoué doit recevoir les échecs exacts du test. Sans cela, le fix ne corrige pas le test, et la pipeline crée un nouveau test qui ne corrige pas non plus le problème. Constaté sur la plupart des cas (8 fois sur 10).

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-101.
