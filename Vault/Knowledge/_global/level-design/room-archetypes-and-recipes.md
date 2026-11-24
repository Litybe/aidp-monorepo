---
type: note
domain: level-design
tags: [archetypes, recipes, combat-room, reward-room, shaft]
agents: [planner, executor, reviewer]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:map-room-design
---

# Archétypes de salles : recettes par rôle

Pour toute salle : 1 idée, 1 point focal, au moins 2 variation moves, au moins 3 niveaux, sas de 4 cellules à chaque porte. Ces recettes sont des heuristiques à adapter, jamais à recopier.

## Transit / couloir (2x1 à 3x1)

Traversée qui change de hauteur et d'ambiance, 1 élément d'intérêt par 64 cellules de marche, 0-2 ennemis faibles. Recette : sol en 3-4 paliers (écart 1-3), plafond qui monte et descend (variations de 4 ou plus sur un tronçon), 1 alcôve de 4-6 de profondeur (récompense ou prop), 1 vue sur la zone suivante. Interdit : tube droit de plus de 24 cellules.

## Combat / arène (2x1 à 2x2)

Espace lisible où l'on se bat en se déplaçant. Recette : sol irrégulier sur 3 hauteurs, 2-3 plateformes à pas constants (largeurs 5-10, écarts 4-8), 1 mezzanine haute atteignable en 2 sauts, 1 pilier asymétrique (2 de large, 6 de haut) pour casser les lignes de tir, plafond de 9 ou plus au-dessus des zones de saut plein. Population : 1 ennemi par 10 cellules de combat, zone sûre de 4-8 depuis chaque porte.

## Plateformage / précision (1x1 à 2x2)

Une compétence testée, pas un gros gap. Recettes : A, escalier de sauts (marches de 5-6, largeurs 2-4, alternance gauche/droite, hazards au fond de la fosse) ; B, timing (zones sûres de 3 séparées par des dangers de 4, pas constants) ; C, précision (plateformes de 2-3 sous plafond bas de 3-4, pics au sol). Structure teach, test, twist, combine.

## Puits vertical (1x2 à 1x3)

Largeur 10-14, paliers de repos tous les 11 de haut au plus sans wall jump (14-17 seulement avec wall jump), zigzag, entrée et sortie décalées horizontalement, danger visible en bas. Wall-jump seulement si les parois grimpables sont câblées ; sinon double saut (paroi de 8-11 entre paliers). Variation : puits qui s'élargit vers le haut en salle ouverte.

## Salle de capacité (reward, 1x1)

0 ennemi, 0 mort possible (une chute = retour). Alcôve ou piédestal bien éclairé (point focal), seul obstacle visible = celui qui exige la capacité, 1-2 salles de test à faible risque juste après, un verrou déjà vu dans les 3 salles suivantes.

## Salle de verrou (gate, 1x1 à 2x1)

Un obstacle qui dit "pas maintenant" : visible, compris, jamais ambigu. La barrière est lisible depuis le chemin libre, avec le vocabulaire visuel du verrou, et un collectible visible-inatteignable de l'autre côté. Démontrer l'inversion (sans/avec) dans le brief.

## Sauvegarde / hub (1x1)

0 ennemi, feu de camp au point focal, au moins deux sorties pour un hub, sol plat de 12 cellules ou plus, plafond haut, boucle courte vers la salle précédente pour revenir.

## Secret (1x1)

Hors de l'axe de progression, souvent derrière un mur cassable ; au moins 2 indices ; récompense réelle ; environ 1 secret pour 8-12 salles ; un seul langage de mur cassable dans tout le monde.

## Sas de région (1x1 à 2x1)

La dernière salle d'une région reprend la matière de la suivante. Un seul passage, éventuellement un ascenseur ou une porte distinctive ; sauvegarde proche.

## Boss

Au moins 2 modules de large, portes qui se ferment et rouvrent, plateformes issues des capacités déjà acquises, sauvegarde à 2 salles au plus avant, salle en impasse.

## Fragment type

Un fragment alcôve + stalactites + pont one-way se décrit en grille de caractères (`#` solide, `.` vide, `=` pont) et s'applique par patch ciblé à une position donnée.
