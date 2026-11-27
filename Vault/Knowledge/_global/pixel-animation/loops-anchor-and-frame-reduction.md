---
type: note
domain: pixel-animation
tags: [loop, anchor, audit, constraints, unity]
agents: [pixel-animator, pixel-reviewer, pixel-fixer]
status: active
importance: 0.75
updated: 2026-11-24
source: skill:pixel-animation
---

# Boucles, ancre, audit d'animation et format imposé

## Format imposé

Si l'utilisateur ou le profil impose un nombre de frames, une durée ou un fps, c'est la contrainte. On choisit alors les poses clés qui comptent le plus et on joue sur les **durées par frame** (holds) plutôt que d'ajouter des frames. Sans contrainte, partir des valeurs par défaut (idle 4-6 frames, marche 8, course 6, attaque 6). Les durées sont des ms par frame, variables : les poses clés tiennent plus longtemps, les transitions passent vite.

## Workflow pose-to-pose

1. Plan d'animation en tableau : tag, nombre de frames, pour chaque frame nom de pose, durée, dy, ce qui bouge.
2. Structure : `anim_create_cycle {name, baseFrame:1, count, durationsMs}` (copies indépendantes). Une entité = un fichier, un tag par animation ; one-shot en `repeat:1`.
3. Poses clés d'abord (contact, extrêmes, impact), puis intervalles.
4. Vérifier arc et espacement avec `preview onion` ; overlap des parties secondaires avec 1 frame de retard.
5. Contrôles : `preview diff`, `anim_audit`, `lint` sur 1-2 frames clés.
6. Exporter un GIF pour juger en mouvement.

## Boucle invisible

La frame N mène naturellement à la frame 1 ; ne jamais dupliquer la frame 1 à la fin. `anim_audit` signale "loop does not close" (dernière frame trop différente) et une dernière frame identique à la première. Pour un ping-pong (aller-retour), dessiner l'aller et déplier avec `anim_unfold` : Unity ne joue que les tags `forward`.

## Ancre stable

Les pieds sont sur la même ligne dans toutes les frames (sauf saut), sans glissement ; le centre de masse reste cohérent. `anim_audit {tag, anchorLayer:"body"}` mesure l'ancre ; relever la tolérance pour un saut. Les cels liés partagent une image : dessiner sur l'un dessine sur tous (`linkedFrames`). `anim_create_cycle` et `frame_add copyFrom` font des copies indépendantes ; `anim_propagate link:true` crée des liens.

## Outils d'animation

- `anim_offset {layer, from, to, pattern:[0,-1,-1,0]}` : bob rigide d'un calque. Le décalage est **relatif** : ne pas le rejouer après une erreur, calculer le motif inverse.
- `anim_tween {layer, fromFrame, toFrame, easing}` : glisser un calque (FX, objets).
- `cel_copy` : repartir de la frame précédente pour éviter le boil.
- `frame_duration` : régler la durée par frame.

## Tableau de réduction

| Frames | Idle | Marche | Course | Attaque |
|---|---|---|---|---|
| 2 | neutre / bas | contact D / contact G | stride / pass | anticipation / impact |
| 3 | neutre / bas / mi | contact D / pass / contact G | stride D / pass / stride G | antic / smear / impact |
| 4 | table idle | contact-pass-contact-pass | idem | antic / smear / impact / recover |
| 6 | + 2 intermédiaires | sans "Up" | table course | table Slynyrd |

Exception explicite : à 2 frames, la marche perd Pass (contact D / contact G) ; dès 3 frames, Contact et Pass ne s'enlèvent jamais.

## Défauts

Frame dupliquée : redessiner un intervalle ou supprimer la frame et rallonger les durées voisines. Pop : ajouter un intervalle. Animation figée (moins de 1 % de pixels qui changent) : refaire avec un mouvement plus franc. Amplitude excessive : un sprite qui touche le bord du canevas indique un recadrage ou une amplitude à corriger.
