---
type: note
domain: pixel-animation
tags: [idle, breathing, timing, secondary-motion]
agents: [pixel-animator, pixel-art-director, pixel-reviewer]
status: active
importance: 0.75
updated: 2026-11-11
source: skill:pixel-animation
---

# Idle et respiration : frames, durées et mouvement secondaire

## Idle de référence (4 frames, 700 ms)

L'idle est une boucle de 4 à 6 frames pour 600-1000 ms au total. Version de base à 4 frames :

| # | Pose | ms | dy torse / tête | Secondaire |
|---|---|---|---|---|
| 1 | neutre (inspire) | 200 | 0 | |
| 2 | descente | 150 | +1 torse, tête 0 | cheveux 0 |
| 3 | bas (expire) | 200 | +1 / tête +1 | cheveux +1 (retard) |
| 4 | remontée | 150 | 0 / tête +1 | cheveux +1 |

## Règles de l'idle

- Les **pieds ne bougent pas**. Épaules et bras descendent avec le torse ; la tête suit 1 frame plus tard (décalage temporel).
- Au moins un pixel bouge à chaque frame ; jamais deux frames consécutives identiques ("idle mort" = 2 frames avec un bob de 1 px).
- Variante vivante : clignement (yeux fermés pendant 1 frame de 80-120 ms) dans un idle long, ou un idle secondaire rare joué par le jeu.
- À 16 px, si 1 px de mouvement est trop violent, respirer en **sub-pixel** : assombrir/éclaircir la rangée des épaules.
- Cheveux, cape, plume, queue : ils suivent avec 1 frame de retard et dépassent l'arrêt avant de revenir.

## Idle imposé à 2 frames

Si le format impose 2 frames : neutre 400-500 ms et bas 400-500 ms, et faire bouger au moins 2 éléments (torse et cheveux ou cape) pour que l'idle ne paraisse pas mort. Pour 3 frames : neutre / bas / mi. Pour 6 frames : ajouter 2 intermédiaires.

## Idle de combat

Une stance de combat (fight stance) respire plus vite et plus court : 8 frames possibles, poids sur les jambes écartées, arme qui oscille d'1 px. Un idle de créature (slime) utilise du squash & stretch : largeur +1 et hauteur -1, puis l'inverse, à 150 ms par frame.

## Idle d'objets

Objets et pickups : bob 0, -1, -1, 0 à 150 ms et scintillement d'un pixel de highlight sur 2-3 frames. Torche ou flamme : 4-8 frames de 60-80 ms, formes en goutte qui montent.

## Contrôles

- `anim_audit` : pas de frames dupliquées, ancre stable, boucle fermée.
- `preview mode:"diff"` entre frames voisines : pas de pop ni de pixel qui clignote.
- GIF exporté à scale 4 : seule vraie preuve du rythme.

## Idle généré par IA

Pour un idle généré (Pixellab), la sortie est souvent trop agitée ou figée : décrire le mouvement seul (ce qui reste immobile d'abord), mesurer l'amplitude (`top_dy_max`) et retoucher dans Aseprite si besoin (voir tooling).
