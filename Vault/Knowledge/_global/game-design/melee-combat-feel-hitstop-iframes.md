---
type: note
domain: game-design
tags: [combat, hitstop, knockback, i-frames, telegraph, juice]
agents: [planner, analyzer, reviewer, unity-issue-implementer, unity-playtester]
status: active
importance: 0.8
updated: 2026-11-24
source: doc:Docs/GameDesign/research/metroidvania_best_practices.md
---

# Combat mêlée : hit-stop, knockback, i-frames et télégraphes

## Impact et sécurité

Le combat mêlée d'un platformer d'action repose sur des signaux d'impact (feedback) et des fenêtres de sécurité. Pratiques courantes (règle R-43 du recueil) : knockback pour le joueur et l'ennemi, **hit-stop** (gel de quelques frames) de 0,05-0,1 s pour les coups normaux, jusqu'à 0,2 s pour les coups lourds, **i-frames** (frames d'invincibilité) du joueur d'environ 1 s après dégâts.

| Mécanisme | Valeur de départ |
|---|---|
| Hit-stop coup léger | 2-4 frames (environ 0,05 s) |
| Hit-stop coup lourd | 6-10 frames (0,1-0,16 s) |
| Hit-stop de boss ou finisher | jusqu'à 0,2 s |
| I-frames du joueur après dégâts | environ 1 s, avec clignotement (alpha binaire) |
| Knockback | impulsion courte (0,1-0,2 s), plus faible si le coup est léger |
| Flash d'impact (sprite) | 1-2 frames, 40-80 ms au total |
| Screenshake | amplitude faible (1-2 px), 0,1-0,2 s, décroissante |

Le hit-stop et le screenshake sont des effets moteur ; le sprite fournit l'anticipation, le smear, l'impact tenu et le flash.

## Télégraphes

Aucun dégât sans signal. Anticipation d'au moins **0,25-0,4 s** pour une attaque normale, **0,5-0,8 s** pour de gros dégâts, **0,5-1 s** pour un boss, avec animation + son + flash ou teinte. Attaques de zone prévenues au sol (ligne, ombre). Temps de réaction d'au moins 0,3-0,5 s pour un danger rapide. Une seule attaque "ultime" au plus par phase de boss.

## Latence du joueur

L'anticipation du joueur doit rester courte pour un jeu nerveux (80 ms au plus) : chaque frame d'anticipation est de la latence d'input. Combos : chaque coup bufferise l'input suivant (0,1-0,2 s) ; la fin d'un coup remonte au moteur par un événement d'animation.

## Dégâts et i-frames

Pendant les i-frames, le joueur reste mobile, l'ennemi ne peut pas le toucher, mais le joueur peut toujours attaquer. Les hazards persistants (pics) utilisent une fenêtre plus courte ou un respawn. Un i-frame de dash (invincibilité pendant le dash) est un choix de design à documenter dans le brief de capacité.

## Retour d'information

Santé et mana visibles (barres), pickups avec son, mort ennemie lisible (dissolution rapide). Les drops : monnaie ou soin mineurs, un soin garanti toutes les environ 3 rencontres si pas de régénération. Couleur de danger réservée.

## Hitbox et équité

Hitbox du joueur légèrement plus petite que son sprite ; hitbox de dégâts des ennemis légèrement indulgente ; la zone qui blesse est la plus claire visuellement. Pas de dégâts depuis un ennemi hors écran sans télégraphe.

## Vérification en playtest

Mesurer : temps entre l'appui et le premier frame d'attaque, durée du hit-stop perçue, taux de coups reçus sans télégraphe visible, temps d'invincibilité réel. Ajuster par pas de 1-2 frames.
