# UI — éléments et animations

Règle de cohérence : générer d'abord UN élément de référence (ou fournir une capture du jeu), puis le passer en style à tous les autres. Palette Rosy 42 partout.

## 1. Créer un élément UI

| Élément | Outil | Notes |
|---|---|---|
| Panneau, fenêtre, boîte de dialogue, inventaire, HUD complet (192-688 px) | `create_ui_asset` (MCP) | 10 gén. ≤ 256², 15 ≤ 341², 25 au-delà |
| Bouton, slot, barre de vie, cadre d'icône, curseur, petit badge (16-190 px) | REST `generate-ui-v2` (`pixellab_api.py`) | min 16 px ; `concept_image` pour guider ; `target_palette` |
| Icônes de compétences / objets | items.md (set `create_1_direction_object` ou `create_image_pro`) | style UI en `style_images` |
| Police bitmap | `create_font(description, glyph_px 8-64, weight)` → `get_font` | atlas 10x8, ordre `A-Z a-z .,!?:;'"-+()0-9/%*=_$`, pas d'espace |
| Portrait de dialogue | `create_portrait_character` (cf. characters.md) | |

### create_ui_asset
```
create_ui_asset(
  description="dark fantasy inventory window, carved stone frame with gold rivets, parchment inner area",
  width=384, height=256,                 # ratios bornés : carré ≤ 512², 16:9 ≤ 688x384, 4:3 ≤ 600x448…
  elements=["window","tab","button","icon_button","health_bar"],   # échafaudage auto-positionné
  # ou pieces=[{"id":"slot1","kind":"rounded_rect","label":"slot","x":40,"y":40,"w":64,"h":64,"radius":6}, …]  (grille virtuelle 512 sur le grand côté)
  style_image_base64="<capture du jeu / élément de référence>",   # le levier le plus fort pour coller au jeu
  palette=<Rosy 42>, palette_name="Rosy 42", no_background=true, name="InventoryWindow", seed=<int>)
```
`get_ui_asset(ui_asset_id)` → image. Pas de devis : la réponse donne le coût réel.

### generate-ui-v2 (petits éléments)
```bash
python D:/AIDP/skill/art/pixellab-aidp/scripts/pixellab_api.py post generate-ui-v2 body.json --out <dossier>
```
`body.json` :
```json
{"description": "medieval stone button with gold trim, pixel art",
 "image_size": {"width": 64, "height": 24},
 "no_background": true,
 "concept_image": "@frame:ref_button.png",
 "target_palette": "@palette:rosy-42",
 "seed": 1}
```
(`@frame:` = `{"image":…, "size":…}` construit par le script ; voir api-rest.md.)

### Découpe et intégration
- 9-slice : garder des bords réguliers ; régler les `border` dans le Sprite Editor Unity (skill `unity:sprite-editor`) ou `slice_set` Aseprite.
- Plusieurs éléments sur une planche : `pixelart_workbench(["split", "<image>", "--grid", "CxR"])`.
- Normal map UI : `create_normal_map(kind="ui")`.

## 2. Animer un élément UI

| Animation | Outil | Détail |
|---|---|---|
| États bouton (normal / hover / pressed / disabled) | `edit_image_pro_flash(source_image_id ou image_url, description="pressed state: shifted down 1px, darker")` | 5 gén., même canevas → frames superposables |
| Boucle d'idle (cristal qui pulse, cadre qui respire, icône qui flotte) | `animate_image(first_frame_url, action="gentle glowing pulse", frame_count=4-16 pair, no_background=true)` | v3 ; 64x64×8 = 1 gén. |
| Clip long (> 16 frames) | `animate_image_pixminimax(first_frame_url, description, frame_count 4-40 ×4)` | |
| Transition entre deux états (jauge vide → pleine, coffre UI qui s'ouvre) | REST `interpolation-v2` (16-128 px) ou `animate_image(first_frame, last_frame)` | |
| Brillance, sweep lumineux, étincelles, aura, notification | `vfx_workbench(argv=["start","--sprite","<ref élément>"])` → `add_part` → `render` → `export --game-pack` | gratuit ; ou REST `/vfx` (lite 1, pro 6-8) |
| Barre qui se remplit, clignotement, défilement, cycle de couleurs | Déterministe : Unity (fillAmount, shader) ou Aseprite `anim_tween` / `pixelart_workbench edit` | pixel-exact, gratuit — préférer à l'IA |
| Même édition sur toutes les frames (recolor, ajout) | REST `edit-animation-v2` ou `edit_image(image_urls=[…])` | |

Après animation : `pixelart_workbench(["inspect","job:<id>"])`, vérifier que le cadre ne "bave" pas (alignement pixel stable), `correct_pixelart` si scintillement, `reduce_colors(palette_image_url=…)` pour revenir à la palette.
