# Tilesets — création et animation

Avant de générer : vue du jeu (platformer side / top-down / iso), taille de tuile (grille LDtk du projet : 16 ou 32 px, multiple de la grille 8 px), palette Rosy 42. Toujours `mode="pro"` (richesse, textures peintes) ; `standard` (1 gén.) seulement pour un brouillon explicite.

## 1. Créer

### Platformer (side-view) — `create_sidescroller_tileset`
```
stone = create_sidescroller_tileset(
  lower_description="dark stone brick, cracked, subtle moss in mortar",   # corps de plateforme
  transition_description="thick green grass with small flowers",          # dessus
  transition_size=0.25,             # 0 | 0.25 | 0.5 (épaisseur du dessus)
  tile_size=16,                     # 16 | 32
  mode="pro", seed=<int>)
snow = create_sidescroller_tileset(lower_description="dark stone brick, …",  # même corps
  transition_description="snow cover", transition_size=0.25, tile_size=16,
  mode="pro", base_tile_id=<stone base_tile_id>)                            # corps réutilisé, seul le dessus change
```
16 tuiles, fond transparent. 15 gén. ≤ 32 px. `get_sidescroller_tileset(id)` → liens, base_tile_id.

### Top-down (Wang 16 / 25 coins) — `create_topdown_tileset`
```
t1 = create_topdown_tileset(lower_description="deep ocean water", upper_description="sandy beach",
       transition_size=0.25, transition_description="wet sand with foam", tile_size=32, mode="pro",
       view="low top-down",              # = vue des persos
       raggedness=0.3, roundness=1.0, boundary_amplitude=0.1, connect_diagonals=false,
       palette=<Rosy 42>)
t2 = create_topdown_tileset("sandy beach", "green grass", lower_base_tile_id=<t1 base sable>, mode="pro", tile_size=32)
```
- `transition_size` : 0 plat, 0.25 berge, 0.5+ murets (25 tuiles), 1.0 murs pleins. `step_slope` (0.25 seulement) : falaise → pente.
- Chaîner par base_tile_id (dispo immédiatement, pas besoin d'attendre) → terrains raccordés et réutilisables par `create_map`.
- 15 gén. ≤ 32 px, 25 au-delà (64 px pro seulement).
- Export : `/mcp/tilesets/{id}/image?inline=true` + `/metadata` (bounding_box par tuile, `corners` NW/NE/SW/SE lower/upper/transition → règles d'autotile ; `pattern_4x4`). 423 + Retry-After tant que ça génère.

### Autres
- Tuiles indépendantes / iso / hex / octogones / oblique : `create_tiles_pro(description="1). grass 2). stone 3). lava …" ≤ 16, tile_type, tile_size, tile_view, outline_mode="segmentation" pour des bords propres, style_images=[{"image": "<ref>"}])` 10/15 (16 tuiles à 32 px = 10, meilleur rapport). Transition iso/hex : `tile_feature="tileset"`.
- Chemins/routes (18 configs) : `create_path_tiles(description="grass with a dirt road", tile_type="square_topdown", tile_size=32)` 10-25.
- Kit bâtiment (sol, murs, portes, piliers, escaliers, toit) : `create_building_kit(wall_description, floor_description, tile_type, tile_size, layout="materials")` 10 (grid iso 64 px = 25).
- Tuile iso unitaire : `create_isometric_tile(description, size=32, tile_shape="block")`.
- Fond / parallax (non tuilé) : `create_image_pro(description, width, height, no_background=false)` (≤ 792x336, 1 image au-delà de 170 px → 25) ; plusieurs couches : une par plan (lointain, moyen, proche), même palette, `no_background=true` pour les plans avant.

## 2. Animer un tileset (eau, lave, cascade, herbe, torches)

Pas d'outil dédié : choisir selon le besoin. Les tuiles animées s'intègrent dans Unity en `AnimatedTile` (2D Tilemap Extras) ou en sprites animés posés sur la map.

### A. Déterministe, raccord garanti (défaut pour eau / lave / tapis roulant / nuages)
`scripts/tile_anim.py` (Pillow) — chaque frame reste seamless car le décalage boucle sur la tuile :
```bash
python D:/AIDP/skill/art/pixellab-aidp/scripts/tile_anim.py scroll water.png out/ --dx 1 --dy 0 --frames 16     # défilement torique
python D:/AIDP/skill/art/pixellab-aidp/scripts/tile_anim.py cycle lava.png out/ --colors "#ff4400,#ff8800,#ffcc00" --frames 3   # cycle de palette
python D:/AIDP/skill/art/pixellab-aidp/scripts/tile_anim.py mosaic out/frame_000.png preview.png --n 3            # contrôle visuel 3x3
```
`--frames` pour scroll : idéalement taille_tuile / |dx| pour une boucle parfaite. Sortie : `frame_NNN.png` + `strip.png` horizontale.

### B. IA (mouvement organique : vagues, herbe qui ondule)
1. `tile_anim.py mosaic tile.png mosaic.png --n 3` (tuile répétée 3x3).
2. `animate_image(first_frame_url=<upload mosaic>, action="water gently rippling, seamless, no camera move", frame_count=8, no_background=false)` (ou pixminimax pour 12-16+ frames).
3. Télécharger les frames, `tile_anim.py center frames_dir/ out/ --n 3` (recadre la tuile centrale de chaque frame).
4. Contrôle : `tile_anim.py mosaic` sur chaque frame → si couture visible, retoucher (`pixelart_workbench edit`) ou basculer en A.

### C. Décor animé posé sur la tuile (torche, cascade, plante, cristal)
Créer l'élément comme objet (items.md : `create_object_pro_flash` view="side") puis `animate_object(mode="v3")`. Pour une cascade verticale : objet haut (ex. 32x96) + boucle `keep_first_frame=false`.

### D. Tileset Wang entier animé (rivage qui bouge)
Générer l'animation sur une tuile pleine (A ou B), puis recomposer les 16 tuiles frame par frame est coûteux et fragile : préférer animer uniquement la tuile pleine "eau" et laisser les tuiles de transition fixes, ou superposer une couche d'écume animée (C).

## 3. Contrôle
Toujours prévisualiser en carte : `create_map` + `edit_map` (top-down, gratuit) ou une salle test LDtk (skill `ldtk`) / `mcp__aseprite__tileset_create`. Chercher : effet grille, coutures, contraste dessus/corps, lisibilité des collisions vs fond. Retoucher une tuile : `save_to_asset(image=…, target="tileset:<id>")` (planche entière, même taille).
