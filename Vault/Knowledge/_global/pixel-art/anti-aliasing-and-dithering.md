---
type: note
domain: pixel-art
tags: [anti-aliasing, dithering, bayer, banding]
agents: [pixel-artist, pixel-fixer, pixel-reviewer]
status: active
importance: 0.6
updated: 2026-11-11
source: skill:pixel-art
---

# Anti-aliasing manuel et dithering

## Anti-aliasing (AA) manuel

L'anti-aliasing manuel adoucit une marche sur une courbe ou une ligne longue avec 1-2 pixels d'un ton intermédiaire placés à l'intérieur de la marche, entre la couleur de la ligne et celle du fond interne.

- Uniquement entre deux couleurs internes du sprite. Jamais vers le transparent : le fond du jeu est inconnu, on obtient un halo.
- Trop d'AA donne un rendu flou. Sur un sprite de 16 px, presque pas d'AA.
- Les tons intermédiaires doivent exister dans la palette (pas de couleur ajoutée sans accord) ; sinon utiliser la couleur la plus proche de la ramp.
- Le même principe, appliqué à un déplacement de moins d'1 px, donne le sub-pixel animation (voir pixel-animation).

## Dithering (tramage)

Le **dithering** mélange visuellement deux couleurs par un motif (damier, Bayer). Il est utile pour de grands dégradés (ciel, fond), des textures (pierre, sable) et des palettes très limitées.

| Motif | Effet |
|---|---|
| Damier 50 % | mélange moyen, très visible |
| Bayer 25 % / 75 % | dégradé plus fin en 3-4 étapes |

À éviter : petits sprites animés (le motif "grouille" d'une frame à l'autre), visages, zones de moins de 4x4 px.

## Ancrer le dither sur le canevas

Garder le motif ancré sur le canevas (coordonnées absolues) et non sur l'objet : ainsi il ne bouge pas quand l'objet bouge, ce qui évite le scintillement (boil). Dans un sprite animé, on préfère retirer le dithering ou le limiter à une zone qui ne bouge pas.

## Dithering et banding

Une transition entre deux bandes de même largeur produit du banding ; on peut la casser par un dither partiel sur la frontière, ou fusionner un ton. Les dissolutions (mort, fumée) utilisent le dithering qui disparaît progressivement sur 3-4 frames de 80 ms.

## Palette réduite

Quand une IA ou une conversion produit des dégradés lisses, on les ramène dans la palette avec `reduce_colors` (option dithering disponible) ou `color_quantize`, puis on retouche à la main les zones dégradées. Les dégradés lisses ne font pas partie du pixel art : les remplacer par des ramps hue-shiftées à tons discrets.

## Checklist

- AA seulement entre couleurs internes, 1-2 px par marche.
- Aucun dither dans un petit sprite animé, aucun dither sur un visage.
- Motif de dither ancré sur le canevas.
- Aucun pixel semi-transparent (alpha 0 ou 255).
