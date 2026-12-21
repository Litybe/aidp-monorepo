---
id: M-442
kind: gotcha
status: active
route: tooling
paths:
- .github/workflows/pr-checks.yml
tags:
- ci
- unity
- github-actions
- tests
- pixelhood
refs:
- issue:GH-946
- pr:948
- run:20261211-224915-f5d0
- session:ba8188a5-eef0-41c3-a4f6-c0e0602cdd78
confidence: 0.75
evidence: 2
supersedes: M-307
created: 2026-12-11T22:58:22Z
updated: 2026-12-14T22:21:13Z
---

# CI : job 'Tests Unity' SKIPPED n'est pas un échec ; un check vert ne valide pas le jeu

Dans la CI de PR, le job 'Tests Unity' est un wrapper SKIPPED : les vrais tests EditMode/PlayMode tournent sur le runner auto-hébergé Windows et remontent sous 'Tests Unity / Tests Unity' (SUCCESS). Lire ce second check et le commentaire du runner. Un check vert ne prouve pas le comportement en jeu : avant de considérer une feature validée, ouvrir le projet dans Unity, laisser compiler et lancer les tests.
