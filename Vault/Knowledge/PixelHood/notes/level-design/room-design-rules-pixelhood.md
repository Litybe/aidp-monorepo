---
type: note
domain: level-design
tags: [rooms, design-rules, platforming, pixelhood]
agents: []
status: active
importance: 0.8
updated: 2026-11-11
source: doc:Docs/MapDesign/research_notes/room_design.md
---

# PixelHood : règles de conception d'une salle

## Appliquer les principes génériques à PixelHood

Les principes généraux (silhouette non rectangulaire, rythme, lisibilité) s'appliquent avec les chiffres du jeu. Une salle PixelHood est un module de 64 x 37.5 cellules ou un multiple ; la caméra montre environ 48 x 27 cellules, donc chaque écran de défilement doit offrir un point de repère.

## Règles chiffrées

| Règle | Valeur |
|---|---|
| Gap obligatoire sans capacité | 9 cellules au plus |
| Gap double saut | cible 9 |
| Gap dash | 8 au plus |
| Mur franchissable au saut | 6 cellules au plus |
| Plateforme de repos | 3 cellules de large au moins |
| Plafond de passage | 3 cellules de haut au moins |
| Ennemis par écran de caméra | densité modérée : un combat à la fois |

## Étapes

1. Brief de salle : rôle (`RoomType`), biome, entrées, sorties, capacité demandée ou accordée.
2. Silhouette puis blockout IntGrid de `Collisions`.
3. Plateformage calibré sur les métriques du joueur.
4. Ennemis, objets (`PlacedItem`), verrous.
5. Détail visuel (décor, ponts `Bridge2`, échelles, eau).
6. Rendu PNG, métriques automatiques, validation du graphe.

## Sécurité du joueur

Toute chute mortelle (lave, vide) est précédée d'un indice visuel. Une salle de transition entre deux biomes change de matériau et de palette dans le même écran, pas d'un coup.

## Salles spéciales

Save : calme, sans ennemi, feu de camp visible. Shop : sûre, une seule sortie évidente. Boss : arène plate et lisible, sauvegarde juste avant. Entrée et sortie : `PlayerSpawn` et portes alignés sur la direction de progression.
