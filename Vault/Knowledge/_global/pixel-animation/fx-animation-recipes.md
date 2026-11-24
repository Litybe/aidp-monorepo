---
type: note
domain: pixel-animation
tags: [fx, fire, smoke, explosion, particles]
agents: [pixel-animator, pixel-art-director, pixel-reviewer]
status: active
importance: 0.6
updated: 2026-11-24
source: skill:pixel-animation
---

# Effets (FX) pixel art : feu, fumée, explosion, magie, eau

## Principes communs

Les FX ont plus de mouvement que de détail : silhouette forte, 3-4 couleurs, souvent sans contour. Ils vivent sur un calque `fx` ou dans un sprite séparé, avec l'ordre de dessin géré par le moteur. Le straight-ahead (dessin frame après frame) convient aux FX, contrairement au pose-to-pose des personnages.

## Recettes

| FX | Frames | ms | Construction |
|---|---|---|---|
| Feu | 4-8 | 60-80 | formes en goutte qui montent, rétrécissent et se détachent ; ramp rouge, orange, jaune, blanc du bas vers le coeur ; pas de contour |
| Fumée / poussière | 4-6 | 60-100 | cercles qui grossissent, se dispersent, se dissolvent (dither puis disparition) ; couleurs désaturées |
| Explosion | 6-9 | 40-50 au début, 100 en fin | 1 frame flash blanc, boule de feu qui grossit (2 frames), fumée (3-4), débris ; premières frames rapides, fin lente |
| Magie / étincelles | 4-8 | 60-80 | particules sur des arcs, scintillement 1 px, couleur accent saturée réservée |
| Eau / éclaboussure | 4-6 | 60-80 | arc parabolique des gouttes, impact puis retombée |
| Flash d'impact | 1-2 | 40-80 | flash plein écran de sprite (1-2 frames) |
| Étoile / particules d'impact | 2-3 | 40-80 | étoile de 4-8 branches qui grossit puis se fragmente |

## Poussière de réception et de dash

4-6 frames de 60-100 ms (même recette que Fumée / poussière), petits nuages gris-brun désaturés qui s'écartent du point d'impact, posés derrière le personnage et jamais sur la zone qui compte pour la lecture de la pose.

## Couleurs de FX

Les accents saturés (rouge danger, cyan magie) sont réservés au gameplay. Un FX de feu utilise les teintes chaudes de la palette projet ; ne pas ajouter de couleur. Pour un fond clair, un FX sombre (fumée noire) reste lisible ; pour un fond sombre, privilégier des tons clairs. Un FX translucide est le seul cas d'alpha partiel toléré (à valider dans le brief).

## FX générés par outil

Un outil dédié (vfx workbench de Pixellab) assemble des effets animés à partir d'un sprite de référence, avec export de spritesheet et pack de calques ; il est gratuit. Pour des effets déterministes (bob, clignotement, cycle de couleurs), préférer `anim_tween` ou `anim_offset` : pixel-exact et gratuit.

## Intégration

Un FX qui accompagne une attaque se synchronise sur la frame d'impact (frame clé), pas sur l'anticipation. Les FX d'impact durent 1-2 frames pour ne pas masquer le hit-stop. Les FX en boucle (torche : 4-8 frames de 60-80 ms ; aura) respectent les mêmes règles de boucle que les animations : pas de duplicata début/fin.
