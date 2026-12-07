---
id: M-298
kind: gotcha
status: active
route: code
paths:
- C:\UNITY_PROJECT\PixelHood
tags:
- unity
- git
- checkout
refs:
- session:1102f5fa-9015-415a-9038-82bd86233210
confidence: 0.7
evidence: 1
created: 2026-12-01T19:32:18Z
updated: 2026-12-06T20:41:34Z
---

# Vérifier quel checkout Unity ouvre avant de chercher un diff

Quand l'utilisateur ne voit pas de diff dans Unity, vérifier d'abord que Unity ouvre bien le dépôt et la branche attendus (le dépôt Unity PixelHood, sur main). Le travail peut être correct dans un autre checkout. Ce cas s'est produit à la fin de la session.
