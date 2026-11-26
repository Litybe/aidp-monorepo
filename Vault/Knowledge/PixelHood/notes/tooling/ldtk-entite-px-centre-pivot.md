---
type: note
domain: tooling
tags: [ldtk, entities, pivot]
agents: [map-produce, reviewer]
status: active
importance: 0.7
updated: 2026-11-24
source: run:20261115-211850-0f04
---
# LDtk : champ px d'une entité = centre (pivot 0.5), pas le coin

## Règle
Pour une entité LDtk de taille WxH avec pivot 0.5/0.5, le champ `px` désigne le centre. Le coin haut-gauche vaut px - W/2, px - H/2 (règle générale : coin = px - pivot x taille ; avec un pivot 0.5/1, `px` est le milieu du bas). Cf. `_global/tooling/ldtk-format-and-autolayers.md`.

## Pourquoi
Un centre de (440,252) pour une 16x40 donne un coin à y=232, hors de la grille 16 px du calque Entities : la salle ne peut pas s'y aligner. Placée à px (440,260), l'entité couvre les cellules y 30-34 sur la grille.

## Comment appliquer
Avant d'écrire un critère en px, convertir en cellules (coin = px - taille/2, puis diviser par la grille) et vérifier qu'il tombe sur la grille 16 px.

## Evidence
- 2026-11-15 run:20261115-211850-0f04: Revue de PR 469 (GH-458, round 1) : finding F-1 majeur, CA-5 demandait un centre (440,252) impossible sur la grille. Fichier : Assets/MAP_LDTK/Map1.ldtk, salle R1_08_secrete.
