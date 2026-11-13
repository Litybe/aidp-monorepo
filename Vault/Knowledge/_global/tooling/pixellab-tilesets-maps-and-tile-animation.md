---
type: note
domain: tooling
tags: [pixellab, tileset, wang, map, tile-animation]
agents: [pixel-artist, pixel-animator, pixel-art-director, pixel-reviewer]
status: active
importance: 0.7
updated: 2026-11-11
source: skill:pixellab
---

# Pixellab : tilesets, animation de tuiles et aide à la création de maps

## Créer un tileset

Avant de générer : vue du jeu (side, top-down, iso), taille de tuile (grille LDtk du projet : 16 ou 32 px, multiple de la grille de 8 px), palette. Toujours `mode="pro"` (richesse, textures peintes) ; `standard` seulement pour un brouillon explicite.

- **Platformer** : `create_sidescroller_tileset(lower_description, transition_description, transition_size 0|0.25|0.5, tile_size 16|32, mode="pro", seed)` donne 16 tuiles à fond transparent (15 gén. jusqu'à 32 px). Chaîner par `base_tile_id` : le corps est réutilisé, seul le dessus change (neige sur pierre).
- **Top-down** (Wang 16 ou 25 coins) : `create_topdown_tileset(lower_description, upper_description, transition_size 0..1, tile_size 16|32|64, view, raggedness, roundness, ...)`. `transition_size` : 0 plat, 0.25 berge, 0.5 et plus muret (25 tuiles), 1.0 mur plein. Chaîner par `lower_base_tile_id` pour des terrains raccordés. Chaque paire de terrains voisins doit avoir SON tileset, sinon couture droite. Export : image + métadonnées (`corners` NW/NE/SW/SE lower/upper/transition = règles d'autotile).
- **Autres** : `create_tiles_pro` (jusqu'à 16 tuiles indépendantes, iso, hex, octogone), `create_path_tiles` (18 configs de chemins), `create_building_kit`, `create_isometric_tile`.
- **Fond / parallax** : `create_image_pro` par plan (lointain, moyen, proche), même palette, `no_background=true` pour les plans avant.

## Animer un tileset (eau, lave, cascade, torche)

Pas d'outil dédié. Les tuiles animées s'intègrent dans Unity en `AnimatedTile` (2D Tilemap Extras) ou en sprites posés.

- **A, déterministe, raccord garanti** (défaut pour eau, lave, nuages) : un script de défilement torique (`scroll`, `--dx`, `--frames` idéalement taille de tuile / |dx|), de cycle de palette (`cycle`) ou de contrôle de mosaïque 3x3 (`mosaic`).
- **B, IA** (mouvement organique) : mosaïque 3x3 de la tuile, `animate_image` ou pixminimax, recadrage de la tuile centrale de chaque frame, contrôle de mosaïque sur chaque frame ; si couture visible, retoucher ou revenir à A.
- **C, décor animé posé sur la tuile** (torche, cascade, plante, cristal) : objet + `animate_object(mode="v3")`.
- **D, tileset Wang entier animé** : coûteux et fragile ; animer seulement la tuile pleine et laisser les transitions fixes, ou superposer une couche d'écume animée.

## Aide à la création de map

Deux cas.

**Projet avec LDtk** (platformer) : la conception (graphe, gameplay, collisions) vient des skills de level design ; Pixellab fournit l'art dans cet ordre : direction artistique par biome (`create_image_pro` mockup, extraire la palette), tileset par biome, props (`create_1_direction_object` ou `create_object_pro_flash`), fonds parallax, intégration LDtk (planche en tileset LDtk, mapper les 16 tuiles sur les règles d'autotile IntGrid, vérifier le rendu PNG), props dessinés in situ (`create_map_object` avec `background_image` et masque `inpainting`).

**Map top-down gérée par Pixellab** (`create_map`) : terrains en chaîne de tilesets, `create_map(name, tileset_id)`, `get_map` (grille ASCII), `edit_map` (ops `rect`, `path`, avec `dry_run` d'abord), `view_map`, `place_map_object`, `place_map_tiles`. Toutes les opérations de map sont gratuites ; seul l'art généré coûte.

## Bonnes pratiques

Une palette, une vue, une taille de tuile par jeu ; props à l'échelle de la grille (un prop de 2 tuiles = 32 px à grille 16). Plans de fond plus sombres et désaturés, plateformes contrastées, dangers dans une teinte réservée. Varier avec 2-3 variantes de tuile pleine (`create_tiles_pro` avec `style_images`) contre l'effet grille. Toujours prévisualiser en carte (effet grille, coutures, contraste dessus/corps, lisibilité des collisions).

## Livraison

Téléchargement des tuiles et métadonnées par les URLs d'export (code 423 avec Retry-After tant que ça génère). Retouche d'une tuile : `save_to_asset` vers le tileset (planche entière, même taille).
