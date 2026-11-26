# Pixellab MCP — catalogue (source : https://api.pixellab.ai/mcp/docs, nov. 2026)

★ = choix par défaut "meilleur rendu". Le reçu de soumission fait foi pour le coût. `palette` (2-256 hex) + `palette_name` (étiquette seulement) + `max_colors` (2-64) : acceptés partout où listés ; sur `create_character`, `create_topdown_tileset`, `animate_object` ils exigent `mode="pro"`.

## Personnages
- ★ `create_character_pro_flash` : `description`*, `width`/`height` 16-256 ×4, `view` low top-down|high top-down|side, `template_id` mannequin|bear|cat|dog|horse|lion|custom, `source_image_id`/`first_frame_url`/`first_frame_base64`, `style_image{url|base64|source_image_id, usage_description}`, `style_options`, palette, `seed`. 6-17 gén. (8 dir.).
- `create_character` : `mode` v3 (déf.)|pro|standard. v3 : `reference_image_url` (face caméra), `direction_images`, `n_directions` 4|8 (avec réf.), ≤ 256, 2-9 gén. (texte) / ceil(w·h·8/65536) (réf.). pro : `concept_image_url`, `style_character_id`, ≤ 128, 10/15/25. `view` + oblique (standard), `proportions` (preset chibi, heroic…), `outline`, `detail`. Pas de seed.
- `create_character_state` : `character_id`, `edit_description`, `state_name`, `use_color_palette_from_reference`, `override_width/height`, `seed`. 10/15/25.
- `animate_character` : `template_animation_id`, `mode` template|skeleton-v3|v3|pixminimax, `action_description`, `animation_name`, `animation_group_id`, `directions`, `frame_count`, `custom_start_frame_url`, `end_frame_url`, `keep_first_frame`, `ai_freedom` (template), `move`/`poses`/`scale` (skeleton-v3 custom), `subject_description`/`initial_pose` (pixminimax). Coûts : characters.md.
- `get_character` (`include_preview`), `list_characters` (`limit` ≤ 50, `tags`, `search`), `delete_character` (un état, irréversible), `update_character_tags`, `delete_animation` (`animation_group_id`, `direction`).
- `create_portrait_character` (10/15), `get_portrait_character`, `set_character_portrait`, `create_vocal_animation` (~3), `get_vocal_animation`, `create_talking_gif` / `get_lip_sync` (gratuits).

## Objets / items
- ★ `create_object_pro_flash` : `n_directions` 1|8, `view` low top-down|high top-down|side, `width`/`height`, `style_image`, `style_options`, palette, `seed`, `source_image_id`/`first_frame_url`. n=1 : 5/6/9 ; n=8 : 6-17.
- `create_1_direction_object` : `size` 16-256 (≤ 42 → 64 objets, ≤ 85 → 16, ≤ 170 → 4), `item_descriptions`, `style_images` (requis, [] = défaut), `view` top-down|sidescroller, palette. 10/15, statut review.
- `create_8_direction_object` : `size` 24-168, `reference_image_base64` | `style_image_base64` | `style_object_id`, palette. 10/15/25.
- `animate_object` : ★ `mode="v3"` (ceil(w·h·frames/65536), frames 4-16 pair), `animation_description`, `directions` (8 dir. seulement), `frame_count`, `animation_group_id`, `display_name`, `replace_existing`, `custom_start_frame_base64`, `end_frame_base64`, `keep_first_frame`. pro : 10-25/dir., `confirm_cost`.
- `create_object_state` (10/15/25), `select_object_frames`, `dismiss_review`, `get_object`, `list_objects` (`status_filter`, `search`), `delete_object`, `update_object_tags`.
- `create_map_object` : `description`, `width`/`height` 32-400, `view`, `background_image`, `inpainting` (oval|rectangle|mask). Permanent. `get_map_object`.

## Images
- ★ `create_image_pro` : 10-25, candidats (64 à 16-32 px … 1 au-delà de 170), `reference_images` (≤ 4, `usage`), `style_image_url`, `style_copy`, palette, ≤ 512² / 792x336.
- `create_image_pro_flash` : 5/6/9, 16-256 ×4, `style_image`, `no_background` (true), palette, `seed`.
- `create_image_pixen` (1, ≤ 768x340), `create_image_pixflux` (1, img2img `init_image_url`, `color_image_url` palette forcée) : brouillons.
- `get_image` (`index`), `list_images`, `save_to_asset` (rotation, frame d'animation, galerie, tileset), `get_upload_url`, `get_pro_flash_capabilities` (devis gratuit).

## Édition / post-traitement
- ★ `edit_image_pro_flash` (5/6/9, `method` text|reference, `use_color_palette_correction`), ★ `inpaint_image_pro_flash` (5/6/9, masque rect ou PNG noir/blanc pur, `context_image` + `bounding_box`).
- `edit_image` (10-25, plusieurs frames = même édition), `inpaint_image` (10-25), `edit_image_pixen` (1), `transfer_outfit` (10-25).
- `image_to_pixelart_pro_flash` (6), `image_to_pixelart` (1, `faithful`), `unzoom_image` (0.1), `correct_pixelart` (0.1, `strength` 0.1 d'abord), `reduce_colors` (0.1, `palette_image_url`, `dithering`), `create_normal_map` (lite 0.1 / pro 0.5, `kind`, ≤ 32 frames).
- `pixelart_workbench` (gratuit) : `lint`, `inspect`, `score`, `compare`, `measure`, `shade`, `selout`, `repair`, `cluster`, `split`, `join`, `scale`, `extract-palette`, `edit`, `draw` ; `describe cli` pour tout.
- `vfx_workbench` (gratuit) : effets animés (`start --sprite <ref>`, `add_part`, `render`, `export --game-pack`).

## Animation d'images
- `animate_image` (v3 ; `action`, `frame_count` 4-16 pair, `first_frame_url`, `last_frame_url`, `no_background`) — 64x64×8 = 1.
- `animate_image_pixminimax` (4-40 ×4, `direction`, `view`, `subject_description`, `initial_pose`, `enhance_prompt`).
- `animate_with_skeleton_v3` (beta, keypoints COCO-18 par frame, `first_frame_keypoints` via REST `estimate-skeleton`) 2-4.

## Tilesets / tuiles
- ★ `create_sidescroller_tileset` (`mode="pro"` 15/25, `tile_size` 16|32, `transition_size` 0|0.25|0.5, `base_tile_id`, `seed`). `get_/list_/delete_sidescroller_tileset`.
- ★ `create_topdown_tileset` (`mode="pro"` 15/25, `tile_size` 16|32|64, `view`, `transition_size` 0-1, `raggedness`, `roundness`, `boundary_amplitude`/`boundary_seed`, `step_slope`, `connect_diagonals`, `lower/upper_base_tile_id`, palette). `get_/list_/delete_topdown_tileset`.
- `create_tiles_pro` (10/15, ≤ 16 tuiles, `tile_type` hex|hex_pointy|isometric|oblique|octagon|square_topdown, `tile_view`/`tile_view_angle`/`tile_depth_ratio`, `outline_mode` segmentation, `style_images`, `tile_feature="tileset"`). `get_/list_/delete_tiles_pro`.
- `create_path_tiles` (10-25), `create_building_kit` (10-25, `layout="materials"` = 10), `create_isometric_tile` (`get_/list_/delete_isometric_tile`).

## UI / police
- `create_ui_asset` (192-688, 10/15/25, `elements`, `pieces`, `style_image_base64`, palette), `get_/list_/delete_ui_asset`. Petits éléments : REST `generate-ui-v2`.
- `create_font` (`glyph_px` 8-64, `weight`), `get_font`.

## Maps (gratuit)
`create_map`, `list_maps`, `get_map`, `view_map`, `edit_map`, `delete_map`, `place_map_tiles`, `place_map_object`, `list_map_objects`, `move_map_object`, `remove_map_object`. `create_room` / `cut_out_room_furniture` / `get_room` / `list_rooms` : Tier 2.

## Compte / jobs / projets / aide
`get_balance`, `list_jobs` (`include_recent`), `cancel_job` (gratuit), `wait_for_jobs`, `list_projects`, `add_to_project`, `remove_from_project`, `search_help`, `agent_feedback`. Hors usage : `chat_*`, `agent_*`, `sandbox_*`, `search_knowledge` (Phaser).
Ressources MCP : `pixellab://docs/overview`, `pixellab://docs/python/wang-tilesets`, `pixellab://docs/python/sidescroller-tilesets`, `pixellab://docs/unity/isometric-tilemaps-2d`.
