---
type: note
domain: tooling
tags: [pixellab, character, animation, skeleton, templates]
agents: [pixel-artist, pixel-animator, pixel-art-director]
status: active
importance: 0.8
updated: 2026-11-18
source: skill:pixellab
---

# Pixellab : créer et animer un personnage

**Règle de l'utilisateur (2026-11-18, création en v3 depuis le 2026-11-19, prime sur tout le reste) :** recette validée = `create_character(mode="v3", view="side", n_directions=4, reference_image_url=ref du perso de face)` (1-2 gén.) (ou `create_character_state`), puis `animate_character(mode="v3")` **v3 standard** (une direction, start frame = sa rotation, `frame_count`, `keep_first_frame=true`, palette, description cinématique). **Jamais skeleton-v3**, ni template, ni pixminimax. Détail et prompt modèle : skill `pixellab`, `references/validated-workflow.md`.

## Directions

4 directions = south, west, east, north ; 8 directions ajoutent south-east, north-east, north-west, south-west. South est face caméra. Platformer : `view="side"` partout ; seule `east` (et `west`, ou flip X dans Unity) sert.

## Créer un personnage

| Origine | Outil | Notes |
|---|---|---|
| Texte (défaut) | `create_character_pro_flash` | `view` low top-down, high top-down ou side ; `width/height` natifs 24, 32, 32x48, 48, 64, 96x64, 96, 128 ; coût 6 (16-88 px), 7 (92-96), 8 (100-128) |
| Sprite existant | `create_character(mode="v3", reference_image_url=...)` | la référence doit être FACE caméra ; une référence 3/4 décale toutes les directions de 45 degrés ; toutes directions fournies = import 0,25 |
| Concept art | `create_character(mode="pro", concept_image_url=...)` | 10 / 15 / 25 gén., toujours 8 directions |
| Variante, état | `create_character_state` | armure, blessé, arme en main ; 10 / 15 / 25 |
| Reskin d'animations | `transfer_outfit` | 10-25 |
| Portrait de dialogue | `create_portrait_character` puis `create_vocal_animation` | |

Toujours passer `palette` + `max_colors` à Pro Flash. Réutiliser une image existante (`source_image_id`) ne facture que la rotation. Pipeline de casting cohérent : explorer le design avec `create_image_pro` (16 candidats à 64 px), choisir, puis `create_character_pro_flash(first_frame_url=...)`. Regarder la rotation `south` (score) avant d'animer.

## Animer

Soumettre toutes les animations dès la création. `animation_name` est le nom attendu par le projet.

| Cas | Appel | Coût / direction |
|---|---|---|
| Toute animation de personnage (défaut, règle de l'utilisateur) | `mode="v3"` + `action_description` + `frame_count` + `palette` | 1 par direction à 32 px |
| Budget serré | `mode="template"` (+ `ai_freedom`) | 1 |
| Idle, respiration, mouvement subtil, frames imposées | `mode="v3"`, `action_description`, `frame_count` pair 4-16, `keep_first_frame=false` | 1 à 32 px |
| Combo, chorégraphie | skeleton-v3 `move=[...]` ou `poses` | 2-4 |
| Clip long (plus de 16 frames) | `mode="pixminimax"` | 64 px : 8 frames = 1 |
| Interpolation | `mode="v3"` + `end_frame_url` | idem v3 |

Templates humanoïdes utiles (frames) : breathing-idle (4), walking-4/6/8-frames, running-4/6/8-frames, jumping-1 (9), two-footed-jump (7), running-jump (8), running-slide (6), crouching (5), lead-jab (3), cross-punch (6), high-kick (7), fireball (6), taking-punch (6), falling-back-death (7), getting-up (5), backflip (10). Correspondances : hurt vers `taking-punch`, death vers `falling-back-death`, dash/dodge vers `running-slide`, cast vers `fireball`. Les noms `hurt`, `dashing`, `casting`, `shooting` sont refusés.

## Pièges d'animation

- Modes custom (v3, pixminimax) : UNE direction par appel.
- Compléter un groupe : `animation_group_id` + `animation_name` identique.
- v3 stocke la frame de référence en frame 0 (frame_count + 1) sauf `keep_first_frame=false` : pour une boucle, la retirer.
- v3 redessine chaque frame : la sortie sort de la palette, donc `reduce_colors` systématique en un appel.
- Le canevas d'animation est plus grand que le sprite (32 px devient 40-48) : recadrer avec `anim_fit.py`.
- Canevas supérieur à environ 92 px : facturation par lots ; v3 : largeur x hauteur x frames <= 8 x 256 x 256.
- skeleton-v3 custom `idle` à 32 px : figé, à éviter ; utiliser v3.

## Contrôle et export

`get_character` donne statut et URLs. Planche inline : `pixelart_workbench(["inspect","character:<id>:east:<animation>"])`. Plusieurs animations : `["join", ref1, ref2, "--as", "rows"]`. Lint et score, puis téléchargement par spritesheet (row 0 = rotations puis une ligne par animation-direction, `pivot: cell-center`) ou ZIP de frames séparées. Retouche d'une frame : `inpaint_image_pro_flash` puis `save_to_asset` vers la cible du personnage.
