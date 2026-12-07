---
id: M-52
kind: gotcha
status: active
route: tooling
paths:
- skill/
tags:
- bootstrap
- install
- unity-focus
- merge
refs:
- session:0b41a6f5-23e7-4484-bf5f-b593b540dc2d
confidence: 0.7
evidence: 1
created: 2026-11-12T15:27:25Z
updated: 2026-11-24T12:00:00Z
---

# Après merge du skill, relancer bootstrap.ps1 pour que unity-focus existe

Merger le skill ne met pas à jour le binaire aidp installé : `unity-focus` est absent tant que `bootstrap.ps1` n'a pas été relancé. Le checkout local D:\AIDP\skill peut aussi rester sur la branche de feature après le merge, donc il faut le repasser sur main.

À faire sur demande de l'utilisateur : ne pas reconstruire ni réinstaller sans demande (cf. aidp-monorepo M-194).
