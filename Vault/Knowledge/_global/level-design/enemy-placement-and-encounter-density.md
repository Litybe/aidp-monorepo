---
type: note
domain: level-design
tags: [enemies, encounters, density, spawn, hazards]
agents: [planner, executor, reviewer, unity-playtester]
status: active
importance: 0.75
updated: 2026-11-24
source: skill:map-room-design
---

# Placement des ennemis et densité de rencontres par type de salle

## Densité par rôle de salle

| Rôle | Population |
|---|---|
| Transit | 0-2 ennemis faibles |
| Combat / arène | environ 1 ennemi par 10 cellules de longueur de combat (4-8 pour 64 cellules) avec plateformes de repli ; 3-6 en arène |
| Plateforme / précision | 0-2 ennemis + 3-6 hazards par module |
| Gate (verrou) | 0-1 |
| Salle d'obtention de capacité | 0 ennemi, aucune mort possible |
| Récompense | 0 ou 1 garde |
| Sauvegarde / hub | 0 |

Règle absolue : **0 entité de gameplay dans une salle d'un module ou plus est un échec**. Densité d'ennemis rapportée à la longueur de combat (Dead Cells : nombre de monstres = longueur totale de tuiles de combat / ratio ; un monstre dangereux compte comme 10 tuiles). Une salle standard compte 1-3 ennemis ; les rencontres mêlent des rôles complémentaires (tank + flyer, ranged + fodder).

## Placement

- Jamais d'ennemi dans l'axe d'une porte (zone sûre de 4-8 cellules) ni sur un saut précis à l'entrée.
- Jamais d'ambusher sur un saut aveugle sans indice.
- Pas d'ennemis alignés en rang.
- Les ennemis testent la capacité récemment obtenue (après un dash : ennemis qui obligent à dasher).
- Introduction d'un nouvel ennemi en 3 temps : seul dans une salle large, combiné avec un autre type ou la géométrie, puis en nombre.
- Un piège dans une arène est précédé d'un exemple sûr.

## Hauteur de spawn des ennemis au sol

Poser l'entité (pivot pieds) une cellule d'entité **au-dessus** du sol : si la grille d'entités vaut 16 px et le sol est à la ligne `F` (cellules de 8 px, `F` pair), alors `y_entité = F/2 - 2`. Si les pieds sont posés exactement sur la surface (`F/2 - 1`), le collider démarre dans la tuile et l'ennemi traverse le sol au spawn. Prévoir 4 cellules libres au-dessus. Les volants se posent en l'air à 2 cellules ou plus de toute surface, avec gravité nulle sur leur prefab. Corriger dans l'éditeur de niveau (retirer puis ajouter l'entité un cran plus haut), pas dans la scène.

## Rôles d'ennemis par biome

Fodder (1 coup, apprend le rythme), ranged (force à bouger), tank (apprend le timing), flyer (contrôle vertical), ambusher (observation), élite, piège/tourelle : 4-6 types par biome. Un comportement lisible par ennemi, une phrase. Un biome = un ennemi dominant. Au plus 1 mini-boss et 1 boss par biome ; mini-boss au gardien d'un passage ou avant une salle de capacité, nom visible et pattern propre.

## Arène de boss

Au moins 2 modules de large (1,5-3 fois la largeur d'écran), sol lisible, 1-2 plateformes au plus, plateformes exigeant des capacités déjà apprises, entrée qui se ferme avec feedback, sortie qui se rouvre à la mort avec récompense, sauvegarde à 2 salles au plus, course de retour de 30 s visée, 45 s maximum.

## Hazards

Un hazard signature par biome. Pas trop de pics. Jamais la lave comme obstacle réel si elle n'est pas câblée en jeu. Danger rapide visible avant d'être sur le joueur, couleur de danger réservée (orange/rouge saturé).

## Contrôle

Script de métriques : au moins 1 entité par module hors save, secret, transit. Rendu : vérifier que les ennemis ne sont pas alignés et que le point d'entrée est sûr.
