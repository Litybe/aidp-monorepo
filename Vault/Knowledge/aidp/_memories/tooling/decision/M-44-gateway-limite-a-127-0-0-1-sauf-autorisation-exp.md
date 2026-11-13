---
id: M-44
kind: decision
status: active
route: tooling
paths:
- bin/start-gateway-lan.ps1
tags:
- gateway
- lan
- security
- phone
refs:
- session:d53281fa-f49b-4eab-b9e2-80883e67b748
confidence: 0.7
evidence: 1
created: 2026-11-11T21:15:28Z
updated: 2026-11-11T21:15:28Z
---

# Gateway limité à 127.0.0.1 sauf autorisation explicite pour le LAN

Le gateway écoute sur 127.0.0.1 par défaut. Ne pas l'ouvrir au réseau local sans autorisation explicite de l'utilisateur. Si elle est donnée, lancer via bin/start-gateway-lan.ps1 (jeton AIDP_UI_TOKEN). Raison : l'utilisateur n'a pas autorisé l'exposition LAN.
