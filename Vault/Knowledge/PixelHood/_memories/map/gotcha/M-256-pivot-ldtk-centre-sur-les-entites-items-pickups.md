---
id: M-256
kind: gotcha
status: active
route: map
paths: []
tags:
- ldtk
- pivot
- pickup
- unity
refs:
- session:fd352b7a-91e9-4c85-ae1b-b5c436f0eba0
confidence: 0.9
evidence: 1
created: 2026-11-30T18:06:03Z
updated: 2026-11-30T18:06:03Z
---

# Pivot LDtk centré sur les entités items : pickups flottants

Les 10 entités items avaient un pivot LDtk au centre, ce qui faisait flotter les objets au sol. Passer le pivot à 0.5/1 sans déplacer les boîtes. Si un sprite s'enfonce avec le nouveau pivot, recaler avec une hauteur de repos dans PickupBob plutôt que de modifier les .aseprite. Vérifié en Play : les objets sont à 0.000 du sol.
