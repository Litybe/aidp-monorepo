---
id: M-88
kind: gotcha
status: proposed
route: map
paths:
- Map1.ldtk
- Map1.ldtk.meta
tags:
- ldtk
- merge
- uid
- unity
refs:
- session:82a1337f-cec2-41a4-90cf-aaf918f03ff5
confidence: 0.6
evidence: 1
created: 2026-11-14T22:44:42Z
updated: 2026-11-14T22:44:42Z
---

# Fusion LDtk : uids d'entités en conflit entre deux branches

Quand deux branches ajoutent chacune une définition d'entité dans Map1.ldtk, les uids peuvent se chevaucher au merge. Après fusion, vérifier les uids et nextUid, et réattribuer ceux de la branche entrante plutôt que garder les deux. Pour les fichiers .meta (GUID Unity) des prefabs en conflit, reprendre les GUID de main. Non vérifié dans Unity : valider que la map s'importe avant de considérer la fusion saine.
