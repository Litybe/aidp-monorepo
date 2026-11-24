---
type: note
domain: level-design
tags: [ldtk, grid, layers, module, intgrid]
agents: []
status: active
importance: 0.85
updated: 2026-11-24
source: skill:map-create
---

# PixelHood : grille, modules et layers LDtk

## Grille et module

La carte PixelHood utilise des cellules IntGrid de 8 px. Un module de salle standard fait 512 x 300 px, soit 64 x 37.5 cellules : la dernière ligne (y = 37) est partielle et ne reçoit jamais de sol ni d'entité qui dépende d'elle. Les entités se placent sur une grille de 16 px. Côté Unity, le PPU de la map est 16. Le PPU est 16 partout (map et Pixel Perfect Camera) : la caméra 480 x 270 px couvre 30 x 16,9 u, soit 60 x 33,75 cellules de 8 px. Une salle de 64 x 37,5 cellules dépasse donc très légèrement l'écran (64 > 60, 37,5 > 33,75) et ne défile que très peu.

## Layers du projet

| Layer | Type | Contenu |
|---|---|---|
| `Collisions` | IntGrid | 1 Green, 2 Rock, 3 Dirt, 4 Snow, 5 Lava (les valeurs 1 à 4 sont solides, 5 est un danger) |
| `Bridge2` | IntGrid | ponts à sens unique (one-way) |
| `Ladder`, `Bridge_Deco`, `Water` | Tiles | décor et eau, sans collision propre |
| `Entities` | Entities | entités typées par `Entities_Type`, enum `ItemType` pour les objets |

Les valeurs de matériau pilotent à la fois le visuel (auto-layer par biome) et la physique : ne pas utiliser Lava (5) comme décor.

## Champs de level

`RoomType` : Entrance, Exit, Shop, Boss, Save. `Biome` : identifiant du biome pour l'art. Convention de nom : `R<region>_<nn>_<role>` (par exemple une région numérotée, un indice à deux chiffres, un rôle court). Le nom sert au graphe du monde et à la validation : ne pas le changer sans mettre à jour le graphe.

## Règles d'import Unity

Appliquées à l'import des salles : U1 sorting layer `GroundLevel` ; U2 physics layer `Ground` ; U3 `PlatformEffector2D` sur `Bridge2` ; U4 `BoundsCam` pour borner la caméra ; U5 `PlayerSpawn` ; U6 ennemis au sol à `y_entity = F/2 - 2`. U1 à U3 sont automatiques (`LDtkMapPostprocessor`, `Game.Map.MapImportRules`) ; U4 à U6 se contrôlent à la main dans la salle.

## Contrôles avant livraison

Rendu PNG de la salle, mesure des gaps contre les métriques de saut, une seule entrée par porte nommée, `PlayerSpawn` unique par salle d'entrée, `BoundsCam` couvrant le level, ouvrir LDtk, Ctrl+S, puis fermer pour régénérer les auto-layers.
