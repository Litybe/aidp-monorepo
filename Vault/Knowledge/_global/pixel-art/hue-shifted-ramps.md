---
type: note
domain: pixel-art
tags: [palette, ramp, hue-shift, color]
agents: [pixel-art-director, pixel-artist, pixel-reviewer]
status: active
importance: 0.8
updated: 2026-11-24
source: skill:pixel-palette
---

# Ramps hue-shiftées (hue shifting) et construction de palette

## Principe du hue shifting

Une palette pixel art n'est pas une liste de couleurs mais un ensemble de **ramps** (sombre vers clair) qui se répondent. Le **hue shifting** décale la teinte le long de la ramp : les ombres tirent vers le froid (bleu, violet), les lumières vers le chaud (jaune, orange), de 10 à 20 degrés par pas (20 est un maximum). Une ramp sans décalage de teinte ("ramp droite") est terne.

## Règles de ramp

| Paramètre | Règle |
|---|---|
| Pas de teinte | 10-20 degrés par pas |
| Valeur | monte régulièrement, écart de luminance L* d'au moins 8 entre voisins |
| Saturation | pic au milieu, plus basse aux extrémités ; ombres saturées = riches ; lumières désaturées |
| Milieu de ramp | la couleur la plus vive acceptée (jamais saturation et luminosité au maximum ensemble) |
| Gris | légèrement teintés (froid vers chaud), jamais neutres purs |
| Noir | teinté (jamais `#000000` pur sauf style 1-bit/NES) |

## Créer une palette (méthode)

Taille cible par sprite : selon la taille (grille : 16 px au plus 8 ; 24-32 px 8-16 ; 48-64 px au plus 24 ; tileset complet au plus 32) ; pour la palette du projet, 16-32 pour un jeu complet, 32-64 rarement utile. Moins de couleurs, plus de cohérence.

1. Lister les matériaux du projet (peau, cheveux, végétation, pierre, métal, tissu principal, accent/danger, UI) : 4-8 teintes de base.
2. Pour chaque base, choisir le milieu de ramp (vif, valeur moyenne).
3. Générer les ramps (3 tons à 16 px, 3-4 à 32 px, 4-5 à 48-64 px ; minimum 3) avec hue shift, par exemple `palette_ramp {base, steps:5, hueShift:15, saturationShift:0.1}`.
4. **Croiser les ramps** : partager des couleurs entre ramps (le sombre de la peau est un brun du bois ; le clair de l'herbe est un jaune de la lumière). Fusionner tout couple de delta E inférieur à 6 (seuil de fusion à la création de palette ; en review, le défaut « quasi-doublon » est delta E inférieur à 3).
5. Ajouter un contour teinté, une ramp de gris teintés, un blanc cassé, 1-2 accents très saturés réservés au gameplay (rouge danger, cyan magie).
6. Vérifier : aucun problème de ramp, contraste global L* d'au moins 70, au moins 6 niveaux de valeur.

## Presets éprouvés

Si l'utilisateur n'a pas d'exigence, adapter un preset plutôt que réinventer : `endesga-32` (polyvalent, saturé), `resurrect-64` (large), `pico-8` (16 couleurs, très contraste), `gameboy-bgb` (4 verts), `nes` (55). Une palette tirée d'une image de référence se construit en important l'image, en quantifiant à 16 couleurs, en gardant les teintes dominantes comme bases puis en régénérant des ramps propres (une quantification brute donne des couleurs boueuses).

## Répartition par plan

Entités importantes plus saturées que le décor ; plans lointains désaturés (saturation environ -20, contraste -15, luminosité +15) et plus proches de la teinte du ciel. Les accents de gameplay (danger) ne servent jamais pour du décor.

## Interdits

Couleurs hors palette, alpha partiel, dégradés lisses, `color_adjust` sur un sprite déjà palettisé sans re-quantifier, gris neutres partout, noir pur pour l'ombrage, deux couleurs quasi identiques (delta E inférieur à 3 en review ; fusion dès 6 à la création de palette).
