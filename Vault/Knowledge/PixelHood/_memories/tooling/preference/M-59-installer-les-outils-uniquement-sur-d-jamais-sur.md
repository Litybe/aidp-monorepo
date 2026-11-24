---
id: M-59
kind: preference
status: active
route: tooling
paths: []
tags:
- install
- disque
- cargo
refs:
- session:90f4613d-491a-424b-8865-c6071f738215
confidence: 0.9
evidence: 2
created: 2026-11-12T17:27:01Z
updated: 2026-11-24T12:00:00Z
---

# Installer les outils uniquement sur D:, jamais sur C: (sauf les projets Unity)

Ne rien installer sur C: (disque de jeu de l'utilisateur). Si un outil doit être installé (ex. cargo, outils Rust), l'installer sur D: (disque de travail Unity). Outils, toolchains, binaires, caches et données restent sur D:. Exception assumée : les projets Unity sont sur `C:\UNITY_PROJECT\PixelHood` (lane test), `C:\UNITY_PROJECT\PixelHood_lane_dev` et `C:\UNITY_PROJECT\PixelHood_lane_bug`. Raison : l'utilisateur a demandé explicitement de préserver C:.
