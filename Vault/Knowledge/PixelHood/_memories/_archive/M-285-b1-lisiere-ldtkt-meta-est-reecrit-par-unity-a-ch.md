---
id: M-285
kind: gotcha
status: superseded
route: map
paths:
- B1_Lisiere.ldtkt.meta
tags:
- unity
- git
- meta
refs:
- session:99eaddd5-5243-4edd-ad18-fc3db95decd6
confidence: 0.7
evidence: 1
created: 2026-12-01T15:00:42Z
updated: 2026-12-06T20:41:34Z
---

# B1_Lisiere.ldtkt.meta est réécrit par Unity à chaque passage

Le fichier B1_Lisiere.ldtkt.meta apparaît modifié dans git après chaque passage dans Unity : c'est Unity qui le réécrit, un pull ne le touche pas. Ne pas le traiter comme un changement volontaire à committer.
