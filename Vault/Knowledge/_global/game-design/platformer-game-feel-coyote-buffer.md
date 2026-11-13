---
type: note
domain: game-design
tags: [game-feel, coyote-time, jump-buffer, variable-jump, celeste]
agents: [planner, analyzer, reviewer, unity-issue-implementer, unity-playtester]
status: active
importance: 0.85
updated: 2026-11-11
source: knowledge:platformer-game-feel
---

# Game feel d'un platformer : coyote time, jump buffer, saut variable

## Pourquoi ces tolérances

Un platformer réactif de type Celeste ou Hollow Knight pardonne l'imprécision humaine par de petites fenêtres de tolérance (input forgiveness). Elles sont invisibles quand elles sont bien réglées et se sentent immédiatement quand elles manquent ("le jeu a mangé mon saut"). Valeurs de départ à calibrer en playtest ; toutes vivent dans une configuration (ScriptableObject), jamais en dur.

| Tolérance | Définition | Valeur de départ |
|---|---|---|
| **Coyote time** (saut de grâce) | le joueur peut encore sauter brièvement après avoir quitté un rebord | 0,08-0,15 s (5-9 frames à 60 fps) |
| **Jump buffer** (tampon de saut) | un appui juste avant l'atterrissage est mémorisé et déclenche le saut à l'impact | 0,08-0,15 s |
| **Saut variable** (jump cut) | relâcher le bouton coupe la montée | vitesse montante multipliée par 0,4-0,5 au relâchement |
| **Apex modifier** | gravité réduite près du sommet pour plus de contrôle | gravité à 50-70 % quand la vitesse verticale est proche de zéro |
| **Gravité de chute accrue** | tombe plus vite qu'il ne monte | multiplicateur 1,5-2,5 |
| **Input buffer d'action** | attaque, dash mémorisés pendant une action | 0,1-0,2 s |
| **Corner correction** | pousse le joueur de 1-3 px quand sa tête frôle un coin de plafond | jusqu'à 3-4 px |
| **Ledge grab / step assist** | aide pour monter un petit rebord | selon contrôleur |

## Le coyote time en pratique

Le compteur démarre quand le joueur quitte le sol sans avoir sauté ; il est consommé au saut. Il rallonge la portée effective d'un gap : portée = vitesse horizontale multipliée par (temps de vol + temps de coyote). Conséquence de level design : la distance maximale franchissable augmente de vitesse x coyote (par exemple 6 u/s x 0,15 s = 0,9 u), donc un verrou sans capacité doit rester infranchissable avec cette marge.

## Le saut variable

Un jump cut qui coupe la montée de moitié donne une hauteur minimale (tap) d'environ 25 % de la hauteur max. Cela affecte directement les verrous : un double saut "théorique" de 13 cellules devient 10-12 cellules en pratique si le joueur relâche tôt. Concevoir sur la valeur réaliste, pas théorique.

## Mouvement type Celeste

Débloquer le dash avant le double saut ; le dash se recharge au sol pour garder les puzzles lisibles ; la grimpe coûte de l'endurance pour garder le tempo. Un dash arrête le mouvement vertical (modèle Mega Man / Hollow Knight). Un wavedash ou un mouvement avancé est un sequence break volontaire, jamais requis.

## Réactivité

- Premier mouvement visible de la montée dès la frame qui suit l'appui (animation d'anticipation courte, 80 ms au plus).
- Pas de perte de contrôle pendant une réception (60-100 ms au plus, sauf grande chute).
- Vitesse de l'air proche de la vitesse au sol pour un contrôle précis.
- Input lu dans `Update`, bufferisé, appliqué dans `FixedUpdate`.

## Vérification

Mesurer en jeu : hauteur de saut max/min, portée, fenêtre de coyote, latence input vers pixel. Tester avec une manette et un clavier. Comparer les valeurs calculées aux valeurs mesurées (les valeurs de design issues du code sont des calculs tant qu'elles ne sont pas mesurées).
