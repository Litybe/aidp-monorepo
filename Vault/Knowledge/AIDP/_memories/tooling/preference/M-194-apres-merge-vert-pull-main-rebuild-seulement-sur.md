---
id: M-194
kind: preference
status: active
route: tooling
paths:
- D:\AIDP\bin
tags:
- desk
- daemon
- build
- git
- merge
- workflow
refs:
- session:8e6acd14-37f3-4d80-b3a5-44104245d933
- session:0a8dabb9-2f1d-4e70-915d-673b491d11cb
confidence: 0.9
evidence: 2
supersedes: M-439
created: 2026-11-22T10:29:44Z
updated: 2026-12-20T13:46:29Z
---

# Après merge vert : pull main, rebuild seulement sur demande

Quand la CI est verte : merger la PR puis faire git pull sur main en local. Ne pas rebuilder aidp-desk.exe ni le daemon sans demande explicite ; signaler qu'un rebuild est disponible.
