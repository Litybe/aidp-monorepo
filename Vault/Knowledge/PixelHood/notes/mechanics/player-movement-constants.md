---
type: note
domain: mechanics
tags: [player, movement, jump, dash, metrics]
agents: []
status: active
importance: 0.9
updated: 2026-11-24
source: skill:map-create/references/constants.md
---

# PixelHood : constantes de mouvement du joueur et métriques de salle

## Constantes physiques

Les métriques de conception de PixelHood sont exprimées en cellules de 8 px (grille IntGrid LDtk). Constantes du joueur : gravité 29.43 u/s2, impulsion de saut 14 u/s, multiplicateur de coupe de saut (jump cut) 0.5, vitesse horizontale 12 cellules/s. `BetterJumping` est désactivé : la hauteur dépend uniquement de l'impulsion et de la coupe de saut. Collider du joueur environ 1.6 x 2.1 cellules : un passage de 4 cellules de haut sur 3 de large est confortable ; 3 x 2 est serré (volontaire, à réserver aux boyaux et défis).

## Distances franchissables (en cellules)

| Métrique | Valeur |
|---|---|
| Hauteur de saut maximale | 6.7 |
| Saut court (tap) | environ 1.7 |
| Portée horizontale d'un saut | 11.4 (environ 13.2 avec coyote time de 0.15 s) |
| Double saut | +H en hauteur : 13.3 (2 x H) est une **hauteur**, pas une portée ; portée horizontale du double saut environ 19 |
| Dash | 8 |
| Saut + dash | environ 19 |
| Wall jump | environ 9.6 |

## Règles de conception qui en découlent

La portée de saut de référence est 11.4 cellules (décision du 2026-11-24 : constantes actuelles retenues, pas le canon 23). Marges des verrous (cf. `_global/level-design/ability-gates-and-backtracking.md`) : sans la capacité, au moins 1,5 cellule au-dessus du maximum physique coyote inclus ; avec elle, au moins 15 %.

1. Un gap obligatoire sans capacité ne dépasse pas 9 cellules de large (79 % de 11.4 : maximum serré) ; 7 (environ 61 %) est le gap confortable courant. Sans coyote time compter 11.4 au plus.
2. Un mur ou obstacle vertical franchissable au saut simple ne dépasse pas 5 cellules (70-80 % de H). Entre 5 et 8.2 cellules : zone interdite (ni franchissable confortablement, ni verrou).
3. Le verrou de double saut est un verrou en **hauteur** : paroi ou plateforme haute d'au moins 8.2 cellules (H + 1.5) et d'au plus environ 11.3 (2 x H - 15 %). Jamais un gap horizontal de 9, franchissable au saut simple.
4. Le verrou de dash est un gap de 14.7 à 16 cellules (au-dessus de la portée du saut simple avec coyote, sous saut + dash). Jamais un simple trou franchissable au saut : ajouter un obstacle (mur, piques) si besoin.
5. Saut + dash (environ 19) est réservé aux raccourcis facultatifs ou aux défis optionnels, pas au chemin critique.
6. Le wall jump demande une paroi d'au moins 6 cellules de haut, grimpable (sans `ParoiLisse`, qui bloque le grab).
7. Toute plateforme de repos fait au moins 3 cellules de large.

## Capacités

Dash, WallGrab, DoubleJump (et Transformation si elle est branchée). Elles sont les clés des verrous du monde : chaque verrou ne doit être franchissable qu'avec la capacité nommée dans le graphe, et jamais avec une combinaison involontaire des autres.

## Ennemis existants

Dragon, Ghost, MiniBoss, Skelette, WereWorlf, DummyEnemy (orthographe du code conservée). Les ennemis au sol apparaissent à `y_entity = F/2 - 2` (règle U6 de l'import).
