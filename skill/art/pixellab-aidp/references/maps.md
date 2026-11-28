# Aide à la création de map

Deux cas. Toutes les opérations de map Pixellab sont gratuites : seul l'art généré coûte.

## A. Projet Unity + LDtk (platformer, ex. mixandjam-celestemovement)
La conception (graphe de salles, gameplay, collisions) relève des skills `map-create` → `map-world-design` → `map-room-design` → `ldtk`. Pixellab fournit l'art, dans cet ordre :

1. **Direction artistique par biome** : `create_image_pro(description="<biome> platformer room mockup, side view, …", width=320, height=180, no_background=false)` (10 gén., 1-4 candidats) → valider l'ambiance et extraire la palette (`pixelart_workbench(["extract-palette","job:<id>"])` ou `mcp__aseprite__palette_*`).
2. **Tileset** par biome : `create_sidescroller_tileset(mode="pro", tile_size=<grille>)`, variantes de surface via `base_tile_id` (tilesets.md).
3. **Props / décor** : set cohérent `create_1_direction_object(view="sidescroller", item_descriptions=[…])` ou `create_object_pro_flash(view="side")` ; animés via `animate_object`.
4. **Fonds parallax** : `create_image_pro` par plan (tilesets.md §Fond).
5. **Intégration LDtk** : télécharger la planche, l'ajouter comme tileset LDtk (skill `ldtk`), mapper les 16 tuiles sur les règles d'autotile IntGrid ; vérifier le rendu PNG de la salle (skill `ldtk` preview).
6. **Prop dessiné in situ** (s'insère parfaitement dans une salle déjà peinte) : `create_map_object(description, background_image={"type":"base64","base64":"<capture de la zone>"}, inpainting='{"type":"oval","fraction":0.4}', view="side")` (~30-90 s) → `get_map_object`. Masque perso : `{"type":"mask","mask_image":"…"}` (blanc = zone générée).

## B. Map top-down gérée par Pixellab (`create_map`)
1. Terrains : chaîne de `create_topdown_tileset(mode="pro")` reliés par base_tile_id (ex. océan→sable→herbe→forêt) ; chaque paire voisine doit avoir SON tileset, sinon couture droite.
2. `create_map(name, tileset_id=<un tileset de la chaîne>, project_id?)` → toutes les tilesets connectées (même taille, base partagée) sont attachées.
3. `get_map(map_id)` → grille ASCII (une lettre par cellule) ; `edit_map(map_id, ops=[{"op":"rect","terrain":"grass","x":0,"y":0,"width":30,"height":20}, {"op":"path","terrain":"water","points":[[2,5],[12,8],[25,6]],"width":3}], dry_run=true)` puis sans `dry_run`. `terrain:"none"` efface.
4. `view_map(map_id)` → rendu image (terrain + objets) ; signale les paires sans tileset de transition et l'appel qui les crée.
5. Objets/personnages : `place_map_object(map_id, placements=[{"object_id":…,"x":3,"y":4}, {"character_id":…,"x":5,"y":5,"direction":"south"}])` ; `list_map_objects`, `move_map_object`, `remove_map_object(asset_id=…)` pour retirer toutes les occurrences.
6. Map en tuiles pro (iso, hex, building kit) : `create_map(tile_group_id=<list_tiles_pro>)` + `place_map_tiles(ops=[{"op":"place","layer":0,"tile":5,"cells":[[q,r]],"level":0,"stack":2}, {"op":"add_group","tile_group_id":…}])`.
7. Exporter : `view_map` (image) ; métadonnées des tilesets pour reconstruire la map dans le moteur (autotile Wang via `corners`). Guides moteur : ressources MCP `pixellab://docs/python/wang-tilesets`, `pixellab://docs/unity/isometric-tilemaps-2d`.

## Bonnes pratiques
- Une palette, une vue, une taille de tuile par jeu ; props à l'échelle de la grille (un prop de 2 tuiles = 32 px à grille 16).
- Lisibilité gameplay : plans de fond plus sombres/désaturés, plateformes contrastées, dangers dans une teinte réservée.
- Varier : 2-3 variantes de tuile pleine (`create_tiles_pro` avec `style_images` du tileset) contre l'effet grille.
- Rooms Pixellab (`create_room`) : Tier 2 requis, indisponible sur ce compte.
