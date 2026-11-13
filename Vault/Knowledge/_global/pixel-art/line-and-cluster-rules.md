---
type: note
domain: pixel-art
tags: [lines, clusters, jaggies, orphans, doubles]
agents: [pixel-artist, pixel-fixer, pixel-reviewer]
status: active
importance: 0.75
updated: 2026-11-11
source: skill:pixel-art
---

# Lignes propres, clusters et bruit (jaggies, doubles, orphelins)

## Segments réguliers d'une ligne pixel art

Une ligne de 1 px se juge à la longueur de ses segments : une pente propre a des segments réguliers (1-1-1, 2-2-2, 3-3-3) ou alternés régulièrement (2-1-2-1). Les lignes à 45 degrés (1-1-1) et les horizontales/verticales sont les plus nettes, puis les pentes 1:2 et 1:3. Une pente qui "hésite" (2-2-1-1-2) se lit comme un défaut.

- Une **courbe** est une suite de segments qui grandissent ou diminuent de façon monotone : 4-3-2-1-1-2-3-4.
- Jamais 3-1-3 : une bosse isolée dans la progression est un **jaggy** (marche irrégulière).
- Dans l'outil, utiliser l'option `pixelPerfect: true` sur les `line` pour retirer les pixels d'angle.
- Correction type d'un jaggy : redistribuer les segments (2-2-1-1 devient 2-1-2-1 ou 2-2-2).

## Doubles (elbows)

Un **double** est un pixel en L qui épaissit localement une ligne de 1 px, typiquement dans un coin. On le retire, sauf si le contour est volontairement épais partout. Dans une zone remplie (pas une ligne de 1 px), un "double" signalé par le lint avec sévérité `info` est en général un faux positif : on juge toujours le finding sur l'aperçu zoomé.

## Clusters (groupes de pixels)

Un **cluster** est une zone contiguë d'une même couleur ; il est lisible quand sa forme est simple et sa taille d'au moins 2-3 px. Un pixel isolé au milieu d'une autre couleur (**orphelin**, orphan pixel) est du bruit, autorisé seulement pour un reflet spéculaire, une pupille, une étincelle ou un détail volontaire.

- Trop de couleurs sur une petite surface fabrique du bruit : on réduit le nombre de tons au lieu d'en ajouter.
- Les cheveux se dessinent en mèches (clusters), pas en lignes parallèles.
- Les détails d'1 px disparaissent en mouvement : à simplifier ou grossir à 2 px minimum.

## Banding et pillow shading liés aux lignes

Le **banding** apparaît quand 2 bandes parallèles de même épaisseur se suivent le long d'un bord ; l'image paraît floue ou en escalier. Corrections : varier la largeur des bandes, décaler leurs marches, fusionner un ton, ou ditherer la transition. Le **pillow shading** (anneaux d'ombre qui suivent le contour) est traité dans la note d'ombrage.

## Tableau de correction rapide

| Défaut | Symptôme | Correction |
|---|---|---|
| Jaggy | marches irrégulières | segments réguliers |
| Double | pixel d'angle sur ligne 1 px | retirer le pixel d'angle |
| Orphelin | pixel seul | fusionner dans un cluster ou retirer |
| Banding | bandes parallèles alignées | varier largeur/décalage, fusionner |
| Détail sous-pixel | trait 1 px qui clignote | simplifier, grossir |
| Contour irrégulier | épaisseur variable | 1 px partout |

## Pièges d'outil

Les règles du lint sont des heuristiques : un orphelin qui est un oeil ou un reflet est voulu. Le contour automatique (`outline`) dessine autour du contenu du calque ciblé ; sur un calque vide il ne fait rien, donc l'appliquer au calque `body` ou fusionner d'abord. Pour un contour sélectif, appliquer l'outline puis `replace_color` par zones.
