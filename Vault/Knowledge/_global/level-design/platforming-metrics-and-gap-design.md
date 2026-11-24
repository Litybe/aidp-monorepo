---
type: note
domain: level-design
tags: [platforming, gaps, jump-metrics, difficulty, vertical-passage]
agents: [planner, executor, reviewer, unity-playtester]
status: active
importance: 0.85
updated: 2026-11-24
source: skill:map-room-design
---

# Métriques de plateformage : concevoir sous le maximum du joueur

## Principe

On conçoit toujours **sous** le maximum physique du joueur, jamais au maximum. Mesurer en tuiles ou cellules : hauteur max de saut H, distance horizontale max D (à vitesse de course max), distance de dash Dd. Un gap égal au saut maximum exige un saut au pixel près et frustre (Suzy Cube) ; Yacht Club Games évite les gaps de 5 pour un saut de 5, construit des défis de 3-4 et évite la zone ambiguë 5-6 : la destination est soit clairement atteignable, soit clairement non.

## Zones de conception d'un gap

| Zone | Fraction de la portée horizontale max D |
|---|---|
| Confortable | jusqu'à 65 % |
| Exigeant | 65-75 % |
| Serré (défi) | 75-85 % |
| Ambigu, à éviter | 85-90 % |
| Interdit | au-dessus de 90 % sans intention |

Une marche montante : 70-80 % de H au plus. Plafond libre au-dessus d'un saut plein : H + 2 tuiles au moins, sinon le joueur se cogne. Passage libre d'au moins 4 de haut (serré 3) et 3 de large (serré 2).

## La difficulté ne vient pas du gap

Quand la portée de saut est grande, les gaps horizontaux ne sont pas un défi. La difficulté se fabrique avec la **verticalité** (marches de hauteur enchaînées), les **dangers**, le **timing** (zones sûres de 3, zones dangereuses de 4, pas constants) et la **précision** (plateformes de 2-3 cellules). Structure teach, test, twist, combine sur 3-4 écrans, avec un point de reprise sûr (sol de 4 de large ou plus) toutes les 2 séquences.

## Plateformes

Épaisseur de 2 cellules ou plus (une plateforme d'1 tuile permet de se rattraper par collision épaisse ; une collision fine est une tension voulue). Pas constants (largeurs et gaps multiples de 2/3/4), jamais en grille régulière. Toute surface praticable a au moins 6 cellules libres au-dessus (sinon on s'y cogne), sauf boyau secret ou couloir de porte voulus. Pas d'étagère au-dessus d'un sol avec 3 à 5 cellules dessous ; deux plateformes empilées sont séparées de 6 cellules ou plus. Pas de bosse ni de trou de 1-2 cellules dans un sol. Pas de fosse sous un pont avec moins de 4 cellules libres. Préférer un escalier plein (marches de 4) à des plateformes flottantes rapprochées.

## Passage vertical entre deux salles

La montée finit sur un rebord bas de la salle du haut, de part et d'autre du trou, et la montée totale reste de 8 cellules au plus depuis l'appui de la salle du bas (avec le double saut, au moins 5 cellules de marge latérale). Ne jamais demander de monter de 10 cellules ou plus dans un puits puis de se poser de côté. Dans une cheminée, poser un pont relais one-way (8 cellules au plus sous l'appui précédent, 5 sous la sortie) et un plafond de 4 cellules ou plus au-dessus de la cible. Le verrou se place dans la salle du bas, pas dans le passage.

## Puits verticaux

Largeur 10-14 cellules (au moins 2 fois la largeur de saut, ou 6-10 tuiles pour un wall jump), paliers de repos toutes les 11 cellules au plus sans wall jump (limite du double saut) et toutes les 14-17 cellules seulement avec wall jump, zigzag, entrées haute et basse décalées, danger visible en bas en cas de chute libre (sol sûr ou piques annoncés).

## Accès au pied d'un verrou

La plateforme d'appel d'un verrou doit être atteignable sans capacité par un chemin lisible, idéalement deux escaliers visibles depuis l'entrée. Un seul escalier caché fait croire que c'est infranchissable.

## Validation

Lint de jouabilité par script : surfaces inaccessibles sans capacité (saut simple) et même avec le double saut, plafonds bas, trous étroits. Seuls les verrous voulus restent inaccessibles sans capacité ; la liste "inaccessible même au double saut" est vide. Valeurs calculées à confirmer en jeu par playtest.
