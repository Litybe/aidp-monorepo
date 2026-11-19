---
id: M-143
kind: gotcha
status: archived
route: tooling
paths:
- D:\AIDP\gateway\ui-token.txt
tags:
- gateway
- auth
- ui-token
- launcher
- windows
refs:
- session:762fefcf-4afb-4473-88b4-7dc064adfaf6
confidence: 0.9
evidence: 1
created: 2026-11-18T17:00:16Z
updated: 2026-11-19T12:52:59Z
---

# Le token de l'UI web se lit dans ui-token.txt, pas dans AIDP_UI_TOKEN

Le daemon lancé par aidp-launcher.exe ignore la variable d'environnement utilisateur AIDP_UI_TOKEN et lit le token dans D:\AIDP\gateway\ui-token.txt. Une requête avec la variable renvoie 401 sur /api/gateway/status alors que le fichier renvoie 200. Pour vérifier ou fournir le token, lire ce fichier.
