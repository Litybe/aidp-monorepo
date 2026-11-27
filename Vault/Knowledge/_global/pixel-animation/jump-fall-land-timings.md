---
type: note
domain: pixel-animation
tags: [jump, fall, land, squash-stretch, timing]
agents: [pixel-animator, pixel-art-director, pixel-reviewer]
status: active
importance: 0.75
updated: 2026-11-24
source: skill:pixel-animation
---

# Saut, chute et réception (jump, fall, land) : tags, frames et durées

## Tags séparés

Le saut se décompose en tags distincts, chacun avec sa durée ; les tags en boucle (`jump_up`, `fall`) alternent, les autres sont one-shot (`repeat:1`).

| Tag | Frames | ms | Pose |
|---|---|---|---|
| `jump_start` | 1-2 | 60-80 | anticipation : squash (-2 en hauteur, +2 en largeur), genoux fléchis, bras en arrière |
| `jump_up` (boucle) | 1-2 | 100 | stretch (+1-2 en hauteur, -1-2 en largeur), bras levés, jambes tendues |
| `jump_apex` | 1-2 | 100-150 | corps compact, jambes repliées, transition (hold) |
| `fall` (boucle) | 2 | 100 | bras levés, cheveux/cape vers le haut, 2 frames qui alternent légèrement |
| `land` | 2-3 | 60 / 80 / 100 | squash fort à l'impact (-2 en hauteur, +2 en largeur au plus) puis retour neutre ; poussière en FX |

## Saut en un seul tag

Si un seul tag `jump` est imposé : anticipation 80 ms, impulsion 60, montée 100, apex 150, descente 100, réception 80, retour 100 (7 frames). Les poses d'extrêmes gardent les durées les plus longues (apex 150).

## Volume conservé

Le squash & stretch conserve le volume : +1 de largeur correspond à -1 de hauteur, dans la plage de ±1-2 px de twelve-principles-in-pixels (jamais plus de 2 px de déformation). Il vaut pour le personnage souple ; une armure ou une caisse (objet rigide) ne se déforme pas, on joue alors sur la pose et la poussière.

## Ancre et contrôle

L'ancre des pieds est libre pendant le vol : relever `anchorTolerance` pour `anim_audit` sur un saut. À la réception, les pieds reviennent exactement sur la ligne d'ancre et le corps descend de 2 px au plus avant de remonter à la pose neutre. Le moteur décide du moment de passage `jump_up` vers `fall` (changement de signe de la vitesse verticale) ; l'animation ne doit pas dépendre d'un temps fixe.

## Lien gameplay

Les temps d'anticipation sont de la latence d'input : pour un jeu nerveux, l'anticipation du saut reste inférieure ou égale à 80 ms, et le premier mouvement de montée est visible dès la frame qui suit l'appui. La réception ne doit pas bloquer le contrôle plus de 60-100 ms, sauf chute de grande hauteur. Les poses `jump_up` et `fall` sont des boucles de 2 frames pour couvrir des durées de vol variables sans coupure.

## Double saut et variantes

Un double saut réutilise `jump_up` avec un effet (anneau, éclat) et une rotation ou un salto court de 3-6 frames. Wall jump : pose collée au mur (1-2 frames), puis impulsion. Dash aérien : voir dash, dégât, mort.

## Défauts fréquents

Saut "flottant" (pas de squash à l'impact, pas d'anticipation), pop (le volume ou la position change trop d'un coup : ajouter un intervalle), apex trop court (le saut n'a pas de suspension : tenir 100-150 ms).
