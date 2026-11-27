---
type: note
domain: pixel-art
tags: [outline, selout, contour, readability]
agents: [pixel-art-director, pixel-artist, pixel-fixer, pixel-reviewer]
status: active
importance: 0.65
updated: 2026-11-24
source: skill:pixel-art
---

# Styles de contour (outline) et lisibilité

## Trois familles de contour

Le choix du style de contour (outline) se fait une fois dans le brief et s'applique à tout le set, avec une épaisseur constante de 1 px.

| Style | Description | Quand |
|---|---|---|
| Sombre uniforme (teinté ; noir pur seulement en style 1-bit/NES) | contour uniforme, lisible, look rétro | petits sprites, fonds chargés |
| Sélectif (sel-out, selective outline) | contour = ton le plus sombre de la ramp du matériau voisin ; plus clair côté lumière ; exception propre au sel-out : le contour peut être absent sur le haut éclairé, partout ailleurs il reste à 1 px | rendu plus doux et "pro", sprites 32 px et plus |
| Aucun | séparation par la valeur seulement | décor, fond, tuiles |

Au-dessous de 24 px, un contour plein est conseillé pour la lisibilité. Le noir pur est évité comme couleur d'ombrage (trou visuel) : la couleur de contour d'une palette est un sombre teinté, sauf style 1-bit ou NES.

## Contour intérieur

Le contour intérieur sépare les volumes internes (bras devant le torse) avec un ton sombre de la ramp, pas du noir pur, pour que la silhouette extérieure reste dominante. On ne l'utilise que là où deux volumes de même valeur se touchent.

## Quoi contourner

- Personnages et objets interactifs : contour, pour qu'ils se détachent du décor.
- Décor et fond : pas de contour (ou très léger). Cela sépare le plan de jeu du décor ; un décor ne doit jamais porter un bord net imitant du sol.
- Props décoratifs : sans contour ; props interactifs : avec contour.
- Icônes et items : contour plein, lisible à 16x16, angle 3/4 (dessus et face visibles).

## Contour automatique

L'outil `outline` (mode outside, matrice cross) dessine autour du contenu du calque ciblé. Recette : dessiner le corps sur le calque `body`, appliquer l'outline sur ce calque, puis, pour un sélectif, remplacer les couleurs de contour par zones avec `replace_color` (paramètre `rect`). Vérifier ensuite l'absence de doubles aux angles.

## Halo et alpha

Ne jamais faire d'anti-aliasing vers le transparent : le fond du jeu est inconnu et on obtient un halo. Alpha binaire (0 ou 255). Un liseré clair semi-transparent autour d'un sprite généré par IA est un défaut classique à supprimer.

## Contrôle

Critère de revue : épaisseur constante, même style que les autres assets du set, sujet détaché du fond de jeu (aperçu avec la couleur de fond réelle). Une épaisseur variable est signalée comme "contour irrégulier" et corrigée à 1 px partout.
