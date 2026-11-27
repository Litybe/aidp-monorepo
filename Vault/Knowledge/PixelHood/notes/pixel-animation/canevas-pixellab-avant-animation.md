---
type: note
domain: pixel-animation
tags: [pixellab, scale, canvas]
agents: [pixel-artist, pixel-animator, pixel-reviewer]
status: active
importance: 0.7
updated: 2026-11-24
source: run:20261120-144112-c6b0
---
# Vérifier le canevas du personnage Pixellab avant d'animer

## Règle
Avant d'animer un personnage Pixellab, comparer sa taille de corps à celle des feuilles déjà commitées (idle, walk, hit). Un personnage généré en 48x32 donne un corps d'environ 42x20 px, contre 25x14 px pour un sprite 32x24 : 1,68 fois plus large (42/25) et 1,43 fois plus haut (20/14).

Cas du renard : cette note vient de GH-539 (renard_actions, feuilles de 32x24). Ce n'est pas GH-530 : pour le renard de GH-530, la taille acceptée par l'utilisateur est 48x24 (M-159, ne pas reconsidérer sans demande). L'écart de taille ne bloque que si la cible du ticket est une autre taille.

## Pourquoi
Régénérer depuis la même frame de départ reproduit la même taille : aucune correction de pose ne règle l'échelle, et le redimensionnement est interdit. Le défaut n'apparaît qu'à la revue, une fois les 10 générations dépensées.

## Comment appliquer
Mesurer le bbox de la frame 1 du personnage avant le premier appel animate_character. Si l'échelle ne correspond pas aux feuilles existantes, escalader avant de générer.

## Evidence
- 2026-11-20 run:20261120-144112-c6b0: GH-539 (renard_actions) : findings F1 du verify et recheck, corps 42x20 contre 25x14 ; Pixellab personnage 43350fa3.
