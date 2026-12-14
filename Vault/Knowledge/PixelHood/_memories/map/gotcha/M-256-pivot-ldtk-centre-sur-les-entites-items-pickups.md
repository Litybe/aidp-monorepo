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
- items
- ground
refs:
- session:fd352b7a-91e9-4c85-ae1b-b5c436f0eba0
- session:4be5d652-04f6-4d7c-ba71-ddf567533d06
confidence: 0.9
evidence: 2
supersedes: M-251
created: 2026-11-30T18:06:03Z
updated: 2026-12-13T20:46:46Z
---

# Pivot LDtk centré sur les entités items : pickups flottants

Les 10 entités items avaient un pivot LDtk au centre, ce qui faisait flotter les objets au sol. Pivot à 0.5/1 sans déplacer les boîtes. Si un sprite s'enfonce avec le nouveau pivot, recaler avec une hauteur de repos dans PickupBob plutôt que modifier les .aseprite. Vérifié en Play : objets à 0.000 du sol. Les Veillées posées directement dans Level_1 (hors LDtk) ne passent pas par LDtk : à vérifier à part.
