---
id: M-99
kind: lesson
status: archived
route: tooling
paths: []
tags:
- unity
- test
- fix
- pipeline
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.7
evidence: 1
created: 2026-11-16T11:07:42Z
updated: 2026-11-25T16:13:20Z
---

# Les fix après test Unity corrigent souvent mal le test

Constat : un fix déclenché par un test Unity ne corrige pas correctement le test dans environ 8 cas sur 10. La pipeline crée alors un nouveau test, qui ne corrige pas toujours le problème, et des tickets s'accumulent. Analyser la lane test (fix avec Editor) séparément de la correction du code.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-101.
