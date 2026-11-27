---
type: note
domain: tooling
tags: [pixellab, character, animation, skeleton, templates]
agents: [pixel-artist, pixel-animator, pixel-art-director]
status: active
importance: 0.8
updated: 2026-11-24
source: skill:pixellab
---

# Pixellab : créer et animer un personnage

**Règle de l'utilisateur (2026-11-18, création en v3 depuis le 2026-11-19, prime sur tout le reste) :** recette validée = `create_character(mode="v3", view="side", n_directions=4, reference_image_url=ref du perso de face)` (1-2 gén.) (ou `create_character_state`), puis `animate_character(mode="v3")` **v3 standard** (une direction, start frame = sa rotation, `frame_count`, `keep_first_frame=false`, palette, description COURTE et simple, ex. « The character climb a ladder, back facing »). **Jamais skeleton-v3, ni template, ni pixminimax pour les personnages** (règle de l'utilisateur). Pas de Pro ni Pro Flash pour créer un personnage. Cette règle « uniquement V3 » vaut pour les personnages et leurs animations ; tilesets, images libres et items gardent leurs outils Pro. Détail et prompt modèle : skill `pixellab`, `references/validated-workflow.md`.

## Directions

4 directions = south, west, east, north ; 8 directions ajoutent south-east, north-east, north-west, south-west. South est face caméra. Platformer : `view="side"` partout ; seule `east` est générée (`west` = flip X dans Unity), sauf animation orientée demandée explicitement (ex. montée d'échelle de dos = `north`).

## Créer un personnage

| Origine | Outil | Notes |
|---|---|---|
| Personnage (défaut, règle de l'utilisateur) | `create_character(mode="v3", view="side", n_directions=4, reference_image_url=...)` | la référence (générée avec Pixellab, jointe au ticket) doit être FACE caméra ; pas de concept, style ni palette en v3 ; 1-2 gén. ; une référence 3/4 décale toutes les directions de 45 degrés ; toutes directions fournies = import 0,25 |
| Concept art, texte seul | `create_character(mode="pro")`, `create_character_pro_flash` | interdit pour les personnages (règle de l'utilisateur : v3 uniquement) ; Pro 10 / 15 / 25 gén., Pro Flash 6-8 gén. |
| Variante, état | `create_character_state` | armure, blessé, arme en main ; 10 / 15 / 25 |
| Reskin d'animations | `transfer_outfit` | 10-25 |
| Portrait de dialogue | `create_portrait_character` puis `create_vocal_animation` | |

Réutiliser une image existante (`source_image_id`) ne facture que la rotation. Regarder la rotation `south` (score) avant d'animer.

## Animer

Soumettre toutes les animations dès la création. `animation_name` est le nom attendu par le projet. Description d'animation courte et simple. `skeleton-v3`, `template` et `pixminimax` sont interdits pour les personnages (règle de l'utilisateur) ; clip de plus de 16 frames : découper en plusieurs animations v3.

| Cas | Appel | Coût / direction |
|---|---|---|
| Toute animation de personnage (défaut, règle de l'utilisateur) | `mode="v3"` + `action_description` + `frame_count` + `palette` | 1 par direction à 32 px |
| Idle, respiration, mouvement subtil, frames imposées | `mode="v3"`, `action_description`, `frame_count` pair 4-16, `keep_first_frame=false` | 1 à 32 px |
| Interpolation | `mode="v3"` + `end_frame_url` | idem v3 |

## Pièges d'animation

- Mode custom v3 : UNE direction par appel.
- Compléter un groupe : `animation_group_id` + `animation_name` identique.
- v3 stocke la frame de référence en frame 0 (frame_count + 1) sauf `keep_first_frame=false` (règle : toujours `false`, donc pas de frame à retirer).
- v3 redessine chaque frame : la sortie sort de la palette, donc `reduce_colors` systématique en un appel.
- Le canevas d'animation est plus grand que le sprite (32 px devient 40-48) : recadrer avec `anim_fit.py`.
- Canevas supérieur à environ 92 px : facturation par lots ; v3 : largeur x hauteur x frames <= 8 x 256 x 256.

## Contrôle et export

`get_character` donne statut et URLs. Planche inline : `pixelart_workbench(["inspect","character:<id>:east:<animation>"])`. Plusieurs animations : `["join", ref1, ref2, "--as", "rows"]`. Lint et score, puis téléchargement par spritesheet (row 0 = rotations puis une ligne par animation-direction, `pivot: cell-center`) ou ZIP de frames séparées. Retouche d'une frame : `inpaint_image_pro_flash` puis `save_to_asset` vers la cible du personnage.
