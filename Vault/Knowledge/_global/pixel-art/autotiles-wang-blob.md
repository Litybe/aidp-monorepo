---
type: note
domain: pixel-art
tags: [tileset, autotile, wang, blob47, bitmask]
agents: [pixel-art-director, pixel-artist, pixel-reviewer]
status: active
importance: 0.75
updated: 2026-11-11
source: skill:pixel-tileset
---

# Autotiles : side12, wang16, blob47 et masques de voisinage

## Choisir le type d'autotile

Un autotile choisit automatiquement la bonne tuile selon ses voisins. Le choix dépend du terrain à couvrir ; le brief de tileset fixe aussi la taille de tuile (8, 16 standard, 32), la vue (side-view ou top-down) et la lumière (haut-gauche, identique aux personnages).

| Type | Nombre de tuiles | Contenu | Usage |
|---|---|---|---|
| `side12` | 12 | 3x3 (coins, bords, centre) + 4 coins intérieurs + tuile isolée | plateforme simple ; "12 tuiles suffisent pour tout faire, sauf pentes" |
| `wang16` | 16 | 4 côtés | îlots, couloirs, simple à automatiser |
| `blob47` | 47 | côtés + coins | terrains organiques complets |

## Masques de bits (bitmask)

- **wang16** : poids N=1, E=2, S=4, W=8 ; numéro de tuile = 1 + masque (somme des côtés pleins).
- **blob47** : poids NW=1, N=2, NE=4, W=8, E=16, SW=32, S=64, SE=128. Un coin ne compte que si ses deux côtés adjacents sont pleins ; cela ramène 256 combinaisons à 47 tuiles.
- Un script de table (`autotile.py table <mode>`) donne pour chaque numéro de tuile le schéma 3x3 de ses voisins : c'est exactement ce qu'il faut dessiner. Le même script génère une carte de test à partir d'un masque (`#` plein, `.` vide).

## Dessiner les tuiles

1. Dessiner d'abord la tuile centre (pleine), en clusters de tailles variées, 3-4 tons, valeur moyenne homogène pour qu'elle se répète sans taches.
2. Bords : le bord exposé reçoit le traitement de surface (cap d'herbe de 2-4 px aux brins irréguliers qui dépassent, arête éclairée, ombre sous le surplomb) et se raccorde au centre.
3. Coins extérieurs arrondis (coupe de 1-3 px), coins intérieurs qui ombrent l'angle.
4. Fabriquer un bord depuis un autre par flip ou stamp (`grid_tool.py`).
5. Assembler une carte de test et juger raccords, répétition et lisibilité du sol jouable.

## Autotile dans les outils

LDtk applique des règles auto-layer sur un IntGrid (motifs de voisinage 1/3/5/7) ; Unity utilise des Rule Tiles ou des tilemaps. Pixellab fournit des tilesets Wang de 16 tuiles (sidescroller) ou 16-25 tuiles (top-down) avec une métadonnée `corners` (NW, NE, SW, SE : lower/upper/transition) qui donne les règles d'autotile. Exporter en grille pure sans padding et noter le nombre de colonnes pour le moteur (Unity : Grid By Cell Size).

## Checklist autotile

- Toutes les tuiles du mode existent et se raccordent dans la carte de test.
- Aucune couture visible entre deux tuiles identiques.
- Tuile centre sans élément trop contrasté (il trahirait la grille).
- Taille de tuile respectée, aucune couleur hors palette.
