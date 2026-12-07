---
id: M-305
kind: gotcha
status: active
route: map
paths:
- Assets/MAP_LDTK/Map1.ldtk
tags:
- ldtk
- unity
- colliders
- reimport
refs:
- session:53f7cd77-daf6-4ee9-88a4-c0f5c1dae2b2
confidence: 0.7
evidence: 1
created: 2026-12-01T22:07:55Z
updated: 2026-12-06T20:41:34Z
---

# Map1.ldtk modifié : réimporter dans Unity avant de jouer

Après le merge de l'activation par salle, il faut réimporter Assets/MAP_LDTK/Map1.ldtk dans Unity sur main. Sans ça, les colliders de tuiles vides restent en place et le Play Mode ne reflète pas le changement. La session n'a pas encore testé ce point en Play Mode.
