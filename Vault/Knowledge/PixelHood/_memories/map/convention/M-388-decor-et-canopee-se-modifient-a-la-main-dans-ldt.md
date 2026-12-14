---
id: M-388
kind: convention
status: active
route: map
paths:
- Map1.ldtk
tags:
- ldtk
- canopee
- decor
- decor-light
- biome
- sauvegarde
refs:
- session:3c704f20-583e-437a-a699-265d61d2acd1
- session:6ce64731-2258-49f5-a74c-bc3c569e2ead
confidence: 0.7
evidence: 2
supersedes: M-260
created: 2026-12-03T17:54:57Z
updated: 2026-12-13T20:46:46Z
---

# Décor et canopée : se modifient à la main dans LDtk

Le décor de Map1.ldtk se modifie à la main dans LDtk, pas par code. La canopée est la valeur 6 Canopy du calque Collisions, peinte comme l'herbe ; Canopy_Auto génère les feuillages. Les props sont dans le tileset B1_Lisiere, posés sur Decor_Back et Decor_Front. Après toute sauvegarde de la map depuis LDtk, contrôler en jeu : rayons Decor_Light semi-transparents (une sauvegarde les a déjà rendus opaques), conditions de biome, ordre Decor_Back/Decor_Front.
