---
id: M-43
kind: preference
status: active
route: code
paths: []
tags:
- sqlite
- perf
- startup
refs:
- session:d53281fa-f49b-4eab-b9e2-80883e67b748
confidence: 0.7
evidence: 1
created: 2026-11-11T21:15:27Z
updated: 2026-12-07T21:46:12Z
---

# Charger les données à la demande et les requêter depuis SQLite

Ne pas tout charger au démarrage : charger les données quand on en a besoin. Stocker les infos de pipeline dans SQLite pour une requête SQL rapide plutôt que relire les fichiers de pipeline. Raison : démarrage léger et accès rapide demandés par l'utilisateur.
