---
id: M-8
kind: fact
status: active
route: tooling
paths: []
tags: []
refs:
- issue:GH-255
- run:20261109-142550-3a30
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:04Z
updated: 2026-11-10T07:34:47Z
---

# Scène active obsolète dans l'Editor Unity

Le log Editor de PixelHood contient des exceptions EditorGuard : la scène Assets/Tests/Playtest/Scenes/PlaytestArena.unity est introuvable (scène active périmée). Le compile gate reste ok.
Why: Ces exceptions ressemblent à une erreur de compilation ou d'import alors qu'elles viennent d'une scène active périmée.
How: Avant de juger une erreur Editor.log, vérifier si elle cite une scène inexistante ; ouvrir une scène valide puis relancer.
