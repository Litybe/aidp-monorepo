---
id: M-45
kind: incident
status: active
route: code
paths: []
tags:
- dispatcher
- pause
- api
refs:
- session:d53281fa-f49b-4eab-b9e2-80883e67b748
confidence: 0.9
evidence: 1
created: 2026-11-11T21:15:28Z
updated: 2026-11-11T21:15:28Z
---

# Pause du dispatcher refusée : le champ `paused` manquait dans le corps

Le bouton Pause du dispatcher renvoyait « invalid body: missing field `paused` ». Le front doit envoyer le champ `paused` dans le corps de la requête. Corrigé et vérifié par l'utilisateur.
