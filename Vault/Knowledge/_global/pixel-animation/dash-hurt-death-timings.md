---
type: note
domain: pixel-animation
tags: [dash, hurt, death, flash, one-shot]
agents: [pixel-animator, pixel-art-director, pixel-reviewer]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:pixel-animation
---

# Dash, dégât (hurt) et mort : séquences et durées

## Dash (3-4 frames)

1. Anticipation compressée : 50 ms.
2. Étirement horizontal avec traînée (afterimage ou lignes de vitesse) : 2 frames de 50 ms.
3. Freinage : corps penché en arrière, poussière, 80-100 ms.

Le dash est un déplacement rapide : peu de frames, silhouette très lisible, traînée dans une couleur claire de la palette. Si le moteur applique une gravité nulle pendant le dash, le sprite reste horizontal.

## Dégât / hurt (one-shot, 2-3 frames, environ 300 ms)

1. **Impact** : flash (tout le sprite dans 1-2 couleurs claires de la palette, via calque dupliqué et `color_remap` ou frame dédiée) pendant 60-80 ms.
2. **Recul** : corps rejeté en arrière, tête en arrière, 1-2 px de recul, yeux fermés ou expression de douleur, 150 ms.
3. **Retour** : 100 ms, ou enchaînement direct sur l'idle.

Le flash est un signal de gameplay (i-frames, impact) : il utilise des couleurs de la palette, jamais un blanc hors palette. Pendant les i-frames, le moteur fait clignoter le sprite (alpha binaire ou masquage frame par frame), pas l'animation.

## Mort (one-shot, 6-10 frames, dernière tenue)

Séquence : impact (flash) puis recul / torsion, chute (2-3 frames, l'accélération se traduit par des frames de plus en plus courtes), rebond au sol (1 frame, -1 px), position au sol tenue (dernière frame de 500 ms ou plus, ou tenue par le jeu), puis éventuellement dissolution (pixels qui disparaissent par dithering ou particules, 3-4 frames de 80 ms). Tag en `repeat:1`.

## Génération IA (Pixellab)

Pour les personnages, ne pas utiliser de template, de skeleton ni de pixminimax : règle utilisateur, génération v3 standard avec une description courte. Hurt, mort, dash et cast se décrivent donc en texte court et se retouchent à la main selon les séquences ci-dessus.

## Frames "dégât" pour les ennemis

Un ennemi touché reçoit un flash de 1-2 frames et un recul d'1-2 px ; un boss peut ne pas reculer mais flasher. La mort d'un ennemi standard peut se limiter à 4-6 frames avec dissolution rapide pour libérer l'écran.

## Contrôles

Vérifier que le flash est visible sur le fond de jeu, que le recul ne sort pas du canevas, que la dernière frame de mort est stable (pas de pop au maintien) et que `repeat:1` est posé. `anim_audit` sur l'ancre n'a pas de sens en vol : utiliser l'aperçu strip pour lire la séquence.

## Défauts fréquents

Flash trop long (plus de 100 ms) qui masque la lisibilité du coup suivant, mort sans poids (pas d'accélération de chute), recul trop grand qui fait sortir le sprite de la boîte de recadrage.
