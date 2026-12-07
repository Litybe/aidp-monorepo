---
id: M-104
kind: gotcha
status: proposed
route: tooling
paths: []
tags:
- daemon
- desk
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.45
evidence: 1
created: 2026-11-16T11:41:59Z
updated: 2026-12-05T22:16:34Z
---

# Redémarrer le daemon peut couper le desk sur 127.0.0.1:3001

Redémarrer le daemon peut faire perdre sa connexion au desk ouvert sur http://127.0.0.1:3001, qui affiche alors des données figées. Non vérifié : relancer le desk si ses données semblent figées.
