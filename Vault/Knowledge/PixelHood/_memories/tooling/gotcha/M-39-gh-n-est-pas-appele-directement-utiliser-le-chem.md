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
updated: 2026-11-09T22:22:07Z
---

# gh n'est pas appelé directement : utiliser le chemin complet sous PowerShell

Dans cette session sous Windows, gh a été invoqué avec & 'C:\Program Files\GitHub CLI\gh.exe' depuis PowerShell. Reprendre ce chemin complet plutôt que de compter sur le PATH.
