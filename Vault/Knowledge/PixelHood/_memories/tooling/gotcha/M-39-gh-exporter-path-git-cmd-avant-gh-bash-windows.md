---
id: M-39
kind: gotcha
status: active
route: tooling
paths: []
tags:
- gh
- powershell
- windows
refs:
- session:fdaf86f3-3955-447b-8c25-598d96c55d5e
confidence: 0.7
evidence: 1
created: 2026-11-09T22:22:07Z
updated: 2026-12-13T20:46:46Z
---

# gh : exporter PATH Git/cmd avant gh (bash Windows)

L'environnement réel est bash (git-bash) sous Windows : gh n'est pas sur le PATH. Avant chaque appel gh, exécuter `export PATH="/d/Program Files/Git/cmd:$PATH"`, sinon `git.exe: Access is denied`.
