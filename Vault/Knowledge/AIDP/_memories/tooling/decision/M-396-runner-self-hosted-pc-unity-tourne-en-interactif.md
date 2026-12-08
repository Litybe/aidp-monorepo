---
id: M-396
kind: decision
status: proposed
route: tooling
paths:
- W:\actions-runner
- W:\gha-work
tags:
- ci
- github-actions
- unity
- self-hosted-runner
refs:
- session:a040079d-256e-40ed-ace1-bec864994e34
confidence: 0.6
evidence: 1
created: 2026-12-03T18:41:55Z
updated: 2026-12-07T21:46:12Z
---

# Runner self-hosted pc-unity : tourne en interactif (session 1), dossiers hors du projet

Le runner GitHub Actions self-hosted pc-unity (labels self-hosted, Windows, X64, unity) tourne via run.cmd en session interactive, pas en service Windows. Un raccourci dans le dossier Démarrage le relance à l'ouverture de session. Dossiers : W:\actions-runner (runner) et W:\gha-work (travail), séparés de W:\PixelHood. Le journal ne donne pas la raison du mode interactif. Le runner évite les minutes GitHub facturées.
