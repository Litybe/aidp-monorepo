---
id: M-41
kind: gotcha
status: archived
route: code
paths: []
tags:
- dispatcher
- pause
- api
- gateway
refs:
- session:d53281fa-f49b-4eab-b9e2-80883e67b748
confidence: 0.7
evidence: 1
created: 2026-11-11T20:52:52Z
updated: 2026-11-24T12:00:00Z
---

# Pause dispatcher : le body doit contenir le champ `paused`

L'appel de pause/reprise du dispatcher echoue avec 'invalid body: missing field `paused`' si le body JSON n'envoie pas ce champ. Toujours inclure `paused` (true/false) dans la requete, et ne pas supposer l'etat courant du dispatcher sans le lire.

Archivée le 2026-11-24 (audit des contradictions) : périmée, corrigée (cf. aidp M-45, vérifié par l'utilisateur).
