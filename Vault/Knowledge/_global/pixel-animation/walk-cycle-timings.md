---
type: note
domain: pixel-animation
tags: [walk-cycle, timing, contact, passing]
agents: [pixel-animator, pixel-art-director, pixel-reviewer]
status: active
importance: 0.8
updated: 2026-11-24
source: skill:pixel-animation
---

# Cycle de marche (walk cycle) : poses, timings et réductions

## Cycle par défaut

Le cycle de marche side-view d'un personnage de 24-32 px dure environ 800 ms et boucle sur 8 frames de 100 ms (référence Slynyrd : 80 ms par pose sur 8 frames, soit 640 ms, ou 160 ms par pose sur 4 frames, soit aussi 640 ms ; un cycle un peu plus court que le défaut de 800 ms). Les amplitudes se divisent par 2 environ à 16 px et se multiplient par 1,5-2 à 48-64 px. `dy` est le décalage vertical du torse et de la tête par rapport à la pose neutre (négatif = vers le haut).

| # | Pose | dy | Jambes | Bras |
|---|---|---|---|---|
| 1 | Contact D | +1 | D devant talon au sol, G derrière pointe | extrêmes opposés (bras G devant) |
| 2 | Down D | +1 (point bas) | D à plat, genou fléchi, G décolle | bras revenant |
| 3 | Pass D | 0 / -1 (point haut) | G passe sous le corps | bras le long du corps |
| 4 | Up D | -1 | G en avant en l'air, D pousse | bras se croisent |
| 5-8 | mêmes poses, G et D inversés | | | |

## Règles du cycle

- Le corps descend au contact (dy +1) et monte au passage : sans cette descente, la marche "flotte".
- Bob de la tête en **triangle** (pas sinusoïdal), torse légèrement penché en avant.
- Bras opposé à la jambe. Membres arrière d'un ton plus sombre.
- Pieds au sol sur la même ligne d'ancre, aucun glissement.

## Réduction du nombre de frames

| Frames | Poses conservées |
|---|---|
| 8 | table complète |
| 6 | retirer "Up" (ou le recoil) |
| 4 | Contact D, Pass, Contact G, Pass |
| 3 | Contact D, Pass, Contact G |
| 2 | Contact D, Contact G |

**Contact et Pass ne s'enlèvent jamais**, sauf réduction extrême à 2 frames (Contact D / Contact G, où Pass disparaît). Sous contrainte de frames, garder les poses extrêmes et compenser avec les durées : hold plus long sur le contact, transitions courtes.

## Boucle et tags

Penser le cycle comme un cercle : la frame N mène à la frame 1, ne jamais dupliquer la frame 1 à la fin. `anim_audit` signale "loop does not close" ou une dernière frame identique à la première. Créer le cycle avec `anim_create_cycle {name:"walk", baseFrame:1, count:8, durationsMs:[...]}` (le tag ne couvre que les nouvelles frames ; pour inclure la frame 1, utiliser `frame_add copyFrom:1` puis `tag_set from:1 to:N`). Unity ne joue que les tags `forward`.

## Variantes

Marche triste ou menaçante : même structure, amplitude réduite, durées plus longues. Marche de créature quadrupède : deux pattes visibles par paire, l'arrière plus sombre. Slime : déplacement par saut écrasé (squash à l'impact, stretch en l'air).

## Défauts fréquents

Mouvement "robot" (tout bouge en bloc, espacement constant) : ajouter de l'overlap, de l'ease et des holds. Pieds qui patinent : corriger dy et lancer `anim_audit`. Pop entre frames : ajouter un intervalle, contrôler avec `preview mode:"diff"`. Pixels qui clignotent (boil) : copier la frame précédente et ne modifier que ce qui bouge.
