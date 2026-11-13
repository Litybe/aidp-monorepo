---
type: note
domain: tooling
tags: [pixellab, items, icons, ui, objects]
agents: [pixel-artist, pixel-animator, pixel-art-director]
status: active
importance: 0.7
updated: 2026-11-11
source: skill:pixellab
---

# Pixellab : items, icônes et éléments d'interface

## Sprite d'item

Défaut : `create_object_pro_flash` (`n_directions=1`, `view="side"` pour un platformer, `width/height` natifs). Coût 5 (jusqu'à 96 px), 6 (jusqu'à 208), 9 au-delà. Le `style_image` doit tenir DANS le canevas de sortie (recadrer, jamais redimensionner). La première frame générée est toujours de face (south) : pour un item de profil, `create_image_pro_flash` d'abord, puis `create_object_pro_flash(source_image_id=..., n_directions=1)` (gratuit). Sans palette ni `max_colors`, Pro Flash sort beaucoup de couleurs quasi identiques (36 couleurs à 32 px, score 73) : passer la palette du projet (+ `max_colors` 12-16 à 32 px). Le premier item validé devient l'ancre `style_image` de tous les suivants.

### Finition avant animation (obligatoire si score inférieur à 85)

1. `reduce_colors(image_urls=[rotation], palette_image_url=...)` (0,1).
2. Vérifier : `pixelart_workbench compare` puis `score` (test : 73 vers 88).
3. `save_to_asset(image="job:<job>", target="object:<id>")` AVANT d'animer : les animations déjà faites gardent l'ancien rendu.

## Set d'icônes cohérent

`create_1_direction_object` génère une planche d'objets distincts dans un style commun : `size` 16-256 (42 ou moins = 64 objets, 85 = 16, 170 = 4), `item_descriptions`, `style_images` (une ancre), `view="sidescroller"` ou top-down. Coût 10-15. Statut `review` : `select_object_frames(object_id, indices, common_tag)` ou `dismiss_review`. Variantes d'un item : `create_image_pro` (jusqu'à 64 candidats à 16-32 px). Item 8 directions : `create_object_pro_flash(n_directions=8)` ou `create_8_direction_object(style_object_id)`. Variantes d'état (cassé, doré, ouvert) : `create_object_state`.

## Animer un item

`animate_object(mode="v3", animation_description, frame_count 4-16 pair, keep_first_frame=false)`, meilleure qualité et moins cher que le mode pro ; coût ceil(w*h*frames/65536). Boucle parfaite : `end_frame_base64` = pose juste avant la pose de départ. Plus de 16 frames : `animate_image_pixminimax`. Transformation A vers B : interpolation REST ou `animate_image(first_frame, last_frame)`. Effets (brillance, étincelles, aura) : `vfx_workbench` (gratuit). Animations déterministes (bob de 1 px, clignotement) : `anim_tween`/`anim_offset` ou le workbench, pixel-exact.

## Éléments UI

| Élément | Outil | Notes |
|---|---|---|
| Panneau, fenêtre, dialogue, inventaire, HUD (192-688 px) | `create_ui_asset` | 10 gén. jusqu'à 256 carré, 15 jusqu'à 341, 25 au-delà ; `elements` (échafaudage) ou `pieces` ; `style_image_base64` est le levier le plus fort |
| Bouton, slot, barre de vie, curseur (16-190 px) | REST `generate-ui-v2` | `image_size`, `concept_image`, `target_palette` |
| Icônes de compétence | set d'icônes | style UI en `style_images` |
| Police bitmap | `create_font(description, glyph_px 8-64, weight)` | atlas 10x8 |

Règle de cohérence : générer d'abord UN élément de référence (ou fournir une capture du jeu) et le passer en style à tous les autres. Découpe : bords réguliers pour le 9-slice, bordures réglées dans le Sprite Editor Unity.

## Animer l'UI

États de bouton (normal, hover, pressed, disabled) : `edit_image_pro_flash` (5 gén., même canevas pour superposer). Boucle d'idle : `animate_image` (v3). Transitions : interpolation. Brillance et sweep : `vfx_workbench`. Remplissage de barre, clignotement, cycle de couleurs : déterministe (Unity `fillAmount`, shader, `anim_tween`), pixel-exact et gratuit. Après animation : inspecter, vérifier que le cadre ne "bave" pas, `correct_pixelart` si scintillement, `reduce_colors` pour revenir à la palette.

## Contrôle

Score de 85 ou plus, palette respectée, aucune dérive d'identité entre frames, canevas conforme. Normal maps d'éclairage 2D : `create_normal_map` (0,1 gén. par appel, 32 frames au plus).
