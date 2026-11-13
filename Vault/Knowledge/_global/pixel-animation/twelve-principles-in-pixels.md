---
type: note
domain: pixel-animation
tags: [principles, squash-stretch, anticipation, overlap, sub-pixel]
agents: [pixel-animator, pixel-art-director, pixel-reviewer]
status: active
importance: 0.8
updated: 2026-11-11
source: skill:pixel-animation
---

# Les 12 principes de l'animation adaptés au pixel art

## Table des principes en pixels

Les 12 principes de l'animation se traduisent en valeurs concrètes à 16-64 px. Les durées se règlent en millisecondes par frame (variables), pas en fps uniforme.

| Principe | En pixels |
|---|---|
| Squash & stretch | plus ou moins 1-2 px sur un axe, l'autre compense (volume constant) ; réception, saut, impacts, créatures molles ; pas sur les objets rigides |
| Anticipation | 1 frame (ou 2) dans le sens opposé à l'action, durée proportionnelle au poids |
| Staging | silhouette claire à la frame clé, action lue de profil, arme jamais masquée derrière le corps |
| Pose-to-pose | extrêmes d'abord, intervalles ensuite ; le straight-ahead convient aux FX (feu, fumée, eau) |
| Follow-through & overlap | cheveux, cape, queue, oreilles, arme : 1 frame de retard, dépassement puis retour |
| Slow in / slow out | frames plus longues près des extrêmes, transition rapide : on joue sur les ms |
| Arcs | trajectoire de main ou arme en courbe, vérifiée avec `preview onion` |
| Action secondaire | respiration pendant la marche, clignement, poussière, reflet qui glisse |
| Timing | rapide 40-60 ms, normal 80-120, lourd/tenu 150-300+ |
| Exagération | amplitude d'au moins 1 px franc ; poses extrêmes plus marquées que le réel |
| Solid drawing | volumes constants, lumière qui ne change pas de côté |
| Appeal | expression, pose asymétrique, rythme varié |

Repères de fréquence : 12 fps = 83 ms, 10 fps = 100 ms, 8 fps = 125 ms.

## Sub-pixel animation

Sous 1 px de déplacement, on déplace la **couleur** au lieu de la forme : sur le bord qui monte, le pixel de contour passe à un ton intermédiaire puis à la couleur intérieure à la frame suivante. Usages : respiration d'un sprite 16 px, rotation lente d'un objet, ondulation d'un drapeau, yeux qui glissent. Exige des tons intermédiaires dans la palette et un dessin à la main (op `pixels` de `draw`).

## Smear frames

Un **smear** est une forme allongée et simplifiée qui relie la position précédente et suivante d'un objet rapide (lame vers croissant, poing vers traînée). Couleur : ton clair de l'objet ou blanc teinté ; bord d'attaque net, queue plus fine. Un smear suffit le plus souvent ; 2-3 pour une grande rotation (arme lourde, attaque chargée), 40-60 ms chacun. Jamais de smear sur l'anticipation ni sur la récupération, et il se place entre deux clés, pas sur l'impact.

## Impact et lisibilité du combat

Tenir la pose d'impact (100-300 ms) vaut mieux qu'ajouter des frames. Ajouter un flash d'impact (1-2 frames claires) et des particules (étoile de 4-8 branches, 2-3 frames qui grossissent puis se fragmentent). Le hit-stop et le screenshake sont des effets moteur (en frames de jeu), pas du sprite.

## Checklist "vivant"

Rien n'est figé (au moins 1 px bouge par frame d'idle, pas deux frames consécutives identiques), décalage temporel entre les parties (tête 1 frame après le torse, cheveux 1 frame après la tête), poids (le corps descend de 1-2 px au contact), anticipation avant toute action rapide, arcs, ease, holds sur les poses fortes, silhouette lisible à chaque frame clé, ancre stable, boucle invisible, cohérence de forme.
