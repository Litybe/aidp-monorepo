---
type: note
domain: tooling
tags: [ldtk, json, intgrid, autolayer, entities, format]
agents: [executor, planner, reviewer, analyzer, unity-issue-implementer]
status: active
importance: 0.65
updated: 2026-11-24
source: skill:ldtk
---

# LDtk : structure du fichier, IntGrid, auto-layers et entités

## Structure générale

Un fichier `.ldtk` est un JSON dont la racine contient `defs` (définitions : layers, entities, tilesets, enums, level fields) et `levels` (les salles). Chaque level porte `identifier`, `uid`, `iid`, `worldX`, `worldY`, `pxWid`, `pxHei`, `fieldInstances` (champs de level) et `layerInstances`. Une définition est référencée par `uid` ; une instance a son propre `iid` unique. Ne jamais réutiliser un uid.

## Types de layers

| Type | Contenu | Données |
|---|---|---|
| IntGrid | grille de valeurs entières (collisions, matériaux) | `intGridCsv` : une valeur par cellule, ligne par ligne, 0 = vide |
| AutoLayer | tuiles dérivées d'un IntGrid par règles | `autoLayerTiles` : calculé par l'éditeur |
| Tiles | tuiles peintes à la main | `gridTiles` |
| Entities | objets placés avec champs | `entityInstances` |

La longueur de `intGridCsv` vaut `cWid x cHei` du layer (nombre de cellules = taille en px / taille de grille, arrondi au supérieur : la dernière ligne ou colonne peut être partielle).

## Règles d'auto-layer

Les règles (`autoRuleGroups`) lisent un IntGrid source et posent des tuiles. Une règle a un `size` (1, 3 ou 5 : voisinage carré), un `pattern` de `size x size` valeurs et des `tileIds`.

- Valeur du pattern positive : la cellule doit avoir cette valeur ; négative : ne doit pas l'avoir ; 0 : indifférent ; 1000001 = "n'importe quelle valeur non vide", -1000001 = "vide".
- Les règles sont évaluées dans l'ordre ; la première qui correspond gagne dans son groupe, les groupes s'empilent.
- Flip X/Y, probabilité (`chance`) et décalage permettent de varier sans multiplier les tuiles.
- Un jeu d'autotile 16 ou 47 se traduit en autant de règles de pattern 3x3.

## Entités

Une instance porte `__identifier`, `px` (position en pixels du level du **point de pivot** de l'entité, pas du coin), `width`, `height`, `__pivot` et `fieldInstances`. Coin haut-gauche = `px` - pivot x taille : avec un pivot (0.5, 0.5), `px` est le centre ; avec (0.5, 1), `px` est le milieu du bas. Conversion en cellules : calculer d'abord le coin, puis diviser par `gridSize`. Pivot courant : (0.5, 1) pour un personnage posé au sol, (0, 0) pour un bloc aligné sur la grille (là seulement `px` est le coin). Une erreur sur ce point a produit un critère impossible sur la grille (PR 469, finding F-1 majeur : centre demandé en (440,252), coin à y=232 hors grille 16 px).

### Types de champs

Int, Float, Bool, String, Color, Point, FilePath, Enum (référence à un enum défini), et tableaux de chacun. Un champ d'enum n'accepte que les valeurs de l'enum. Les références d'entité (`EntityRef`) pointent vers l'`iid` d'une autre instance.

## Lecture côté moteur

Un importeur (Unity, Godot) lit `intGridCsv` pour construire les colliders, `autoLayerTiles` ou `gridTiles` pour le visuel, et `entityInstances` pour instancier des prefabs par `__identifier`. Conséquences pratiques :

- Un IntGrid correct mais un AutoLayer non régénéré donne des colliders sans visuel.
- Renommer un `identifier` d'entité casse le mapping vers les prefabs.
- Les coordonnées Y de LDtk descendent, celles d'Unity montent : l'importeur inverse ; en cas de décalage de 1 cellule, vérifier la hauteur partielle de la dernière ligne.

## Pièges

- Hauteur de level non multiple de la grille : dernière ligne partielle, ne pas y placer de sol.
- Modifier une définition (taille de grille d'un layer) après peinture : les données existantes ne sont pas reprojetées.
- Éditer le JSON à la main sans régénérer les iid : doublons, et l'éditeur peut refuser le fichier.
