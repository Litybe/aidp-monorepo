---
type: note
domain: pixel-animation
tags: [run-cycle, timing, flight-pose, climb]
agents: [pixel-animator, pixel-art-director, pixel-reviewer]
status: active
importance: 0.7
updated: 2026-11-11
source: skill:pixel-animation
---

# Cycle de course (run cycle), grimpe, poussée et autres boucles de déplacement

## Course : durées par nombre de frames

Un cycle de course boucle sur 6 frames de 70-90 ms (environ 480 ms). Variantes : 4 frames à 100-120 ms, 8 frames à 60-80 ms. La course diffère de la marche par une phase de vol (flight) où les deux pieds quittent le sol.

| # | Pose | dy | Note |
|---|---|---|---|
| 1 | Contact D | 0 | pied avant sous le genou, corps penché de 10-20 degrés |
| 2 | Down D (absorption) | +1 à +2 | genou fléchi, point bas |
| 3 | Push / Pass | -1 | jambe G passe, poussée |
| 4 | Flight | -2 | deux pieds décollés, jambes étirées |
| 5-6 | Contact G, Down G (ou symétrique de 1-3 pour 6 frames) | | |

## Règles de la course

- Bras pliés à 90 degrés, grande amplitude, poing jusqu'à hauteur du visage.
- Cheveux et écharpe vers l'arrière, avec 1 frame de retard (overlap).
- Style Mega Man : 3 poses (stride, pass, stride miroir) avec le pass réutilisé, soit 4 frames.
- Corps penché vers l'avant : plus la vitesse est grande, plus l'inclinaison augmente.
- Pieds sur la ligne d'ancre aux contacts ; seule la phase de vol quitte le sol (tolérance d'ancre à relever dans `anim_audit`).

## Grimpe (climb)

4 frames de 120 ms, bras et jambes opposés, le corps monte de 2-4 px par demi-cycle. Le déplacement vertical réel est géré par le jeu : l'animation se joue en place.

## Pousser et tirer (push / pull)

4-6 frames lentes de 150 ms, corps très penché, pieds qui glissent peu.

## Dash

3-4 frames : anticipation compressée de 50 ms, puis étirement horizontal avec traînée (afterimage ou lignes de vitesse) sur 2 frames de 50 ms, puis freinage (corps penché en arrière, poussière) de 80-100 ms. Voir la note sur dash, dégât et mort pour les variantes.

## Objets et pickups

Bob de 4 frames (0, -1, -1, 0) de 150 ms, plus un scintillement : un pixel de highlight qui se déplace sur 2-3 frames. Ennemi slime : idle de 4 frames en squash/stretch (largeur +1 et hauteur -1 en bas, l'inverse en haut) à 150 ms.

## Réduction sous contrainte

| Frames | Course |
|---|---|
| 2 | stride / pass |
| 3 | stride D / pass / stride G |
| 4 | contact-pass-contact-pass |
| 6 | table complète |

Les poses gardées sont les extrêmes ; on joue sur les durées pour compenser.

## Contrôle

`preview {mode:"strip", tag:"run"}` pour lire les poses, `onion` pour l'arc des bras et des jambes, `diff` pour la continuité, `anim_audit` pour l'ancre et la boucle, puis un GIF à scale 4 pour juger le rythme réel.
