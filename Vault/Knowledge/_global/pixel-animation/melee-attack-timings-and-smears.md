---
type: note
domain: pixel-animation
tags: [attack, melee, smear, anticipation, hitstop]
agents: [pixel-animator, pixel-art-director, pixel-reviewer]
status: active
importance: 0.8
updated: 2026-11-11
source: skill:pixel-animation
---

# Attaque mêlée : anticipation, smears, impact et récupération

## Structure en 6 frames

Une attaque mêlée (one-shot, 4-6 frames) suit six temps : anticipation, trois smears, follow-through (impact), recover. Durées par arme (Slynyrd Pixelblog 56) :

| Arme | ms par frame | Total |
|---|---|---|
| Épée | 100, 50, 50, 50, 100, 50 | 400 |
| Lance | 200, 50, 50, 50, 150, 50 | 550 |
| Marteau | 250, 50, 50, 50, 300, 100 | 800 |

## Rôle de chaque frame

- **Anticipation** (1 frame, durée selon le poids) : arme ramenée loin derrière, corps en torsion. Jamais de smear dessus.
- **Smears** (1-3 frames de 40-60 ms) : forme simplifiée de l'arc de l'arme (croissant plein dans la couleur claire de la lame ou blanc teinté), membre étiré. Placé entre deux clés, jamais sur l'impact.
- **Follow-through / impact** (1 frame tenue 100-300 ms) : pleine extension, avancée d'1 px vers la cible, pas de smear. Le hold de l'impact vaut mieux que d'ajouter des frames.
- **Recover** (1 frame) puis retour idle. Overshoot : décaler la posture d'1 px pendant 1 frame après la récupération.

## Latence et gameplay

Chaque frame d'anticipation est de la latence d'input : pour un jeu nerveux, anticipation inférieure ou égale à 80 ms. Hit-stop géré par le jeu : 2-4 frames de gel pour un coup léger, 6-10 frames pour un coup lourd ; flash d'impact de 1-2 frames. Hit-stop et screenshake sont des effets moteur, pas du sprite. La zone qui blesse (hitbox) doit coïncider avec le smear et l'impact.

## Tir et incantation (shoot / cast)

Anticipation (bras qui recule ou charge, 1-3 frames avec un FX qui grossit), puis release (recul du corps d'1 px, muzzle flash de 1 frame à 40-60 ms), puis recover.

## Combo

Chaque coup d'un combo est un tag séparé avec sa propre anticipation réduite ; la fin d'un coup remonte au moteur par un événement de fin d'animation. L'enchaînement garde la silhouette lisible : l'arme ne passe pas derrière le corps (staging).

## Réduction sous contrainte

| Frames | Attaque |
|---|---|
| 2 | anticipation / impact |
| 3 | anticipation / smear / impact |
| 4 | anticipation / smear / impact / recover |
| 6 | table complète |

Compenser par les durées : hold plus long sur l'impact, transitions courtes.

## Défauts fréquents

Attaque molle (pas d'anticipation, impact pas tenu) : ajouter anticipation, smear et hold d'impact. Arc cassé : contrôler avec `preview onion`. Smear qui masque la pose : le garder fin, la queue plus mince que le bord d'attaque. Arme qui change de taille entre frames : respecter le solid drawing.
