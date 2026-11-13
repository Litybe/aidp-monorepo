---
type: note
domain: mechanics
tags: [player, movement, jump, dash, metrics]
agents: []
status: active
importance: 0.9
updated: 2026-11-11
source: skill:map-create/references/constants.md
---

# PixelHood : constantes de mouvement du joueur et métriques de salle

## Constantes physiques

Les métriques de conception de PixelHood sont exprimées en cellules de 8 px (grille IntGrid LDtk). Constantes du joueur : gravité 29.43 u/s2, impulsion de saut 14 u/s, multiplicateur de coupe de saut (jump cut) 0.5, vitesse horizontale 12 cellules/s. `BetterJumping` est désactivé : la hauteur dépend uniquement de l'impulsion et de la coupe de saut. Collider du joueur environ 1.6 x 2.1 cellules : un passage doit faire au moins 3 cellules de haut et 2 de large pour être confortable.

## Distances franchissables (en cellules)

| Métrique | Valeur |
|---|---|
| Hauteur de saut maximale | 6.7 |
| Saut court (tap) | environ 1.7 |
| Portée horizontale d'un saut | 11.4 (environ 13.2 avec coyote time de 0.15 s) |
| Double saut | 13.3 théorique, 10 à 12 en pratique, cible de conception 9 (8.5 à 9.5) |
| Dash | 8 |
| Saut + dash | environ 19 |
| Wall jump | environ 9.6 |

## Règles de conception qui en découlent

1. Un gap obligatoire sans capacité ne dépasse pas 9 cellules de large (marge de sécurité sous 11.4) ; sans coyote time compter 11.4 au plus.
2. Un obstacle vertical sans capacité ne dépasse pas 6 cellules ; au-delà, c'est un verrou de double saut ou de wall grab.
3. Un gap conçu pour le double saut vise 9 cellules, jamais la valeur théorique 13.3.
4. Un gap conçu pour le dash vise 8 cellules maximum, sans plateforme intermédiaire.
5. Saut + dash (environ 19) est réservé aux raccourcis facultatifs ou aux défis optionnels, pas au chemin critique.
6. Le wall jump demande une paroi d'au moins 6 cellules de haut, lisse (la `ParoiLisse` bloque le grab).
7. Toute plateforme de repos fait au moins 3 cellules de large.

## Capacités

Dash, WallGrab, DoubleJump (et Transformation si elle est branchée). Elles sont les clés des verrous du monde : chaque verrou ne doit être franchissable qu'avec la capacité nommée dans le graphe, et jamais avec une combinaison involontaire des autres.

## Ennemis existants

Dragon, Ghost, MiniBoss, Skelette, WereWorlf, DummyEnemy (orthographe du code conservée). Les ennemis au sol apparaissent à `y_entity = F/2 - 2` (règle U6 de l'import).
