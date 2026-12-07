---
id: M-89
kind: preference
status: superseded
route: tooling
paths: []
tags:
- unity
- autorisation
- GH-339
- remote
refs:
- session:82a1337f-cec2-41a4-90cf-aaf918f03ff5
confidence: 0.9
evidence: 1
created: 2026-11-14T22:48:25Z
updated: 2026-11-24T18:40:46Z
---

# Autorisation d'interaction Unity accordée en remote (GH-339 uniquement)

L'utilisateur autorise explicitement l'agent à interagir avec Unity (éditeur) pour débloquer les issues, y compris à distance. Ne pas redemander cette autorisation pour les tests Unity liés à GH-339. Elle est limitée à GH-339 et ne vaut pas pour les autres issues. En règle générale, les tests Unity sont lancés par script, pas par l'agent (aidp-monorepo M-105).
