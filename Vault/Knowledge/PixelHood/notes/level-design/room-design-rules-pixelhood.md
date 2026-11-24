---
type: note
domain: level-design
tags: [rooms, design-rules, platforming, pixelhood]
agents: []
status: active
importance: 0.8
updated: 2026-11-24
source: doc:Docs/MapDesign/research_notes/room_design.md
---

# PixelHood : règles de conception d'une salle

## Appliquer les principes génériques à PixelHood

Les principes généraux (silhouette non rectangulaire, rythme, lisibilité) s'appliquent avec les chiffres du jeu. Une salle PixelHood est un module de 64 x 37.5 cellules ou un multiple ; la caméra montre 60 x 33,75 cellules (480 x 270 px à PPU 16, soit 30 x 16,9 u) : une salle d'un module défile très peu (64 > 60 en largeur, 37,5 > 33,75 en hauteur), les salles multiples défilent davantage, et chaque écran de défilement doit offrir un point de repère.

## Règles chiffrées

| Règle | Valeur |
|---|---|
| Gap obligatoire sans capacité | 9 cellules au plus (maximum serré, 79 % de 11.4) ; 7 (environ 61 %) = gap confortable courant |
| Verrou double saut | en hauteur : paroi ou plateforme haute de 8.2 à environ 11.3 cellules, pas un gap horizontal |
| Verrou dash | gap de 14.7 à 16 cellules, jamais un simple trou franchissable au saut (ajouter un obstacle si besoin) |
| Mur franchissable au saut simple | 5 cellules au plus ; de 5 à 8.2 = zone interdite |
| Plateforme de repos | 3 cellules de large au moins |
| Passage libre | confortable 4 de haut x 3 de large ; serré (volontaire) 3 x 2 |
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
