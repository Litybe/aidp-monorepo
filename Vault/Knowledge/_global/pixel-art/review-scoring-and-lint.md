---
type: note
domain: pixel-art
tags: [review, lint, scoring, acceptance]
agents: [pixel-reviewer, pixel-fixer, pixel-art-director]
status: active
importance: 0.8
updated: 2026-11-11
source: skill:pixel-review
---

# Revue d'un asset pixel art : mesures, notation et boucle de correction

## Mesures automatiques

Un asset n'est livré qu'après une revue chiffrée. Les mesures se lancent en parallèle :

| Mesure | Ce qu'on contrôle |
|---|---|
| `sprite_inspect` | taille de canevas, nombre de frames, durées, tags (nom, direction, repeat), calques ; tout écart avec le format imposé est une erreur bloquante |
| `sprite_stats` | nombre de couleurs (perso : au plus 16), hors palette, bbox (marges, pieds sur la ligne d'ancre) |
| `lint` | orphelins, jaggies, doubles, banding, couleurs proches, alpha, hors palette ; sur une frame neutre et 1-2 frames clés |
| `anim_audit {tag, anchorLayer}` | pieds qui glissent, frames dupliquées, boucle ; relever `anchorTolerance` pour un saut |
| `unity_validate` | conformité au profil Unity |

Les règles du lint sont des heuristiques : chaque finding se juge à l'aperçu (zoom sur la `region`).

## Grille de notation sur 5

| Critère | 5 = |
|---|---|
| Lisibilité | identifiable instantanément à 1-2x |
| Forme / anatomie | volumes cohérents, pose dynamique, asymétrie |
| Lumière / volume | source unique, pas de pillow shading, ombre de contact |
| Couleur | palette respectée, ramps hue-shiftées, valeurs séparées, au plus 16 couleurs |
| Propreté | lignes régulières, pas de bruit |
| Mouvement (animation) | vivant, poids, timing varié |
| Conformité | format, palette, nommage, export |

Moyenne inférieure à 4, ou un critère inférieur ou égal à 2 : corrections obligatoires.

## Regard critique

Faire un aperçu à scale 2-3 sur le fond de jeu (`background`), puis zoomé avec `grid:true`. Pour une animation : `strip` (lisibilité des poses), `onion` sur les frames rapides (arc, espacement), `diff` (pas de pop), puis un GIF exporté. Le GIF est la seule vraie preuve du rythme.

## Boucle de correction

1. Lister au plus 3 défauts, les plus visibles d'abord, avec coordonnées et correction prévue.
2. Corriger un défaut à la fois (`draw_grid` de zone, ops `draw`, `color_remap`), aperçu de la zone puis du tout.
3. Re-mesurer. Maximum 3 boucles ; ensuite montrer le résultat avec les défauts restants.

Corrections types : jaggy (redistribuer les segments), double (supprimer le pixel d'angle), banding (décaler les marches, fusionner un ton), pillow shading (ré-ombrer côté opposé à la lumière), couleurs proches (`color_remap`), hors palette (`color_quantize` puis retouche), animation qui glisse (réaligner l'ancre avec `cel_update` ou `anim_offset`), frame dupliquée (redessiner un intervalle ou `frame_delete` et rallonger les durées voisines).

## Livraison

`unity_validate` propre (ou écarts expliqués), `export` (sheet et JSON preset `unity`, GIF ou PNG demandé), aperçu final sauvegardé à côté du sprite, résumé de 3-5 lignes : format, palette, tags et durées, notes, fichiers. Un score de qualité automatique d'au moins 85 est exigé pour un statique et pour chaque animation.
