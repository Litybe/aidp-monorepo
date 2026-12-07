---
id: M-311
kind: gotcha
status: active
route: map
paths:
- Assets/MAP_LDTK/Map1/B1_Lisiere.ldtkt.meta
- Assets/MAP_LDTK/Map1.ldtk
tags:
- ldtk
- unity
- meta
- merge-conflict
refs:
- session:53f7cd77-daf6-4ee9-88a4-c0f5c1dae2b2
confidence: 0.7
evidence: 1
created: 2026-12-02T00:57:57Z
updated: 2026-12-06T20:41:34Z
---

# Ne pas committer le .ldtkt.meta re-sérialisé par l'import Unity

Réimporter Map1.ldtk dans Unity réécrit B1_Lisiere.ldtkt.meta sur environ 15 900 lignes. Cela entre en conflit avec main. Annuler cette modification locale au lieu de la committer, puis réimporter le fichier .ldtk pour régénérer le meta.
