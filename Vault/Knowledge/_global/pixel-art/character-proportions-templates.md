---
type: note
domain: pixel-art
tags: [character, proportions, chibi, top-down, creature]
agents: [pixel-art-director, pixel-artist, pixel-reviewer]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:pixel-character
---

# Proportions de personnages et gabarits par taille de canevas

## Table de gabarits side-view (humanoïde)

Les hauteurs ci-dessous sont celles du personnage, pas du canevas : le canevas ajoute la marge d'animation. "Têtes" = hauteur totale divisée par hauteur de tête. Ce sont des points de départ à adapter au style.

| Canevas | Hauteur perso | Têtes | Tête (h x l) | Torse | Jambes | Bras | Style |
|---|---|---|---|---|---|---|---|
| 16x16 | 12-15 | 2-2.5 | 6x6 | 3-4 | 3-4 | 3 | chibi rétro, yeux 1 px, pas de cou |
| 24x24 | 18-21 | 2.5-3 | 7-8x7 | 5 | 5-6 | 5 | action rétro (16-bit léger) |
| 32x32 | 24-28 | 3-3.5 | 8-9x8 | 7-8 | 8-9 | 7-8 | standard indé, yeux 1x2 ou 2x2 |
| 48x48 | 36-42 | 3,6-4,2 | 10x9 | 11-12 | 14-16 | 12 | détaillé, doigts suggérés |
| 64x64 | 50-58 | 4,5-5,3 | 11x10 | 16 | 22-24 | 18 | quasi réaliste, mains lisibles |

## Règles de proportion

- Largeur des épaules : 1 à 1,5 fois la largeur de tête (chibi : environ la tête).
- Mains et poings d'au moins 2x2 px dès 24 px ; pieds de 2-3 px de long en side-view, pointés dans la direction du regard.
- Entre-jambes (trou négatif) d'au moins 1 px dès 16 px en pose de garde.
- Hanches à 50-55 % de la hauteur en réaliste, 35-40 % en chibi.
- Ligne d'ancre : bas des pieds sur la dernière rangée utile ; centre de masse au centre horizontal du canevas (plus ou moins 1).
- Choisir chibi 2-3 têtes pour 16-32 px, 3-4 têtes pour 32-48 px, 4-5 au-delà.

## Vue top-down (RPG 16x16 / 16x24)

La tête fait 50-60 % de la hauteur (8-9 px sur 16), le corps 5-6 px, les pieds 1-2 px. Directions : bas (face), haut (dos : cheveux, pas de visage), droite (profil) ; la gauche s'obtient par flip. Ombre au sol : ellipse de 8-10 px sur 2 px sous les pieds, dans un sombre de la palette (pas d'alpha).

## Créatures et non-humanoïdes

- **Quadrupède** side-view 32x32 : corps de 18-22 px de long sur 10-12 de haut, pattes de 4-6 px, tête de 7-9 px ; deux pattes distinctes par paire, l'arrière d'un ton plus sombre.
- **Slime / blob** : silhouette en goutte, base plus large que le haut, deux yeux proches du haut, highlight haut-gauche de 2-3 px, ombre au sol.
- **Volant** : les ailes sont la plus grande forme ; prévoir l'envergure maximale du battement dans le canevas.
- **Boss** : multiple du format de personnage (2x ou 3x) avec la même densité de détail par pixel (jamais un "pixel plus fin").

## Brief d'entité

Un brief d'entité contient : canevas, vue, direction de base (side : regarde à droite), identité en 3 mots, trait signature d'au moins 2-3 px, gabarit choisi, espace d'animation (2-4 px de marge latérale, 1-2 au-dessus de la tête), ramps par matériau. Garder la frame 1 comme pose neutre propre (référence des animations) et noter la ligne d'ancre, le centre de masse, la position de la tête, la longueur des membres.

## Pose de base

Même au repos, la pose est dynamique : poids sur une jambe ou jambes écartées, épaules légèrement tournées, tête qui regarde quelque part. En side-view, le torse penche légèrement dans la direction du mouvement. Pour Unity : pivot bottom-center par défaut, hitbox éventuelle en slice `hitbox`.
