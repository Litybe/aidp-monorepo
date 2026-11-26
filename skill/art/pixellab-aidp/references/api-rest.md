# API REST v2 (Pro) — endpoints absents du MCP

Base `https://api.pixellab.ai/v2`, header `Authorization: Bearer <token>` (le même que le MCP). Spéc : `/v2/openapi.json`, docs : `/v2/docs`. Le MCP reste prioritaire ; REST seulement pour ce qui suit.

## Script `scripts/pixellab_api.py`
Lit le token du serveur `pixellab` dans `~/.claude.json` (jamais affiché), envoie, attend le job, enregistre les PNG.
```bash
API=D:/AIDP/skill/art/pixellab-aidp/scripts/pixellab_api.py
python $API post <endpoint> body.json --out <dossier>   # POST + attente du background job + PNG sauvés (frame_000.png…) + result.json
python $API post <endpoint> body.json --no-wait          # rend juste le background_job_id
python $API job <job_id> --out <dossier>                 # reprend l'attente / télécharge
python $API cancel <job_id>                              # annule (gratuit si pas encore exécuté)
python $API get balance                                  # GET /v2/balance
python $API upload image.png                             # POST /v2/uploads → upload:<id> (3 jours, gratuit)
```
Raccourcis dans `body.json` (chemins relatifs au JSON) :
- `"@img:chemin.png"` → `{"type":"base64","base64":…,"format":"png"}`
- `"@frame:chemin.png"` → `{"image": <@img>, "size": {"width":w,"height":h}}`
- `"@size:chemin.png"` → `{"width":w,"height":h}`
- `"@palette:rosy-42"` → `{"colors":[42 couleurs],"name":"Rosy 42"}` (pour `target_palette`, ajouter `max_colors` à la main si besoin : utiliser alors un objet explicite)

## Endpoints utiles
| Endpoint | Usage | Corps (essentiel) |
|---|---|---|
| `generate-ui-v2` | Éléments UI 16-688 px (boutons, barres, slots) | `description`, `image_size{width,height}`, `no_background`, `concept_image` (@frame), `color_palette` (texte), `target_palette{colors,name,max_colors}`, `seed` |
| `interpolation-v2` | Frames intermédiaires entre 2 poses (16-128 px) | `start_image` (@frame), `end_image` (@frame), `action`, `image_size`, `no_background`, `target_palette`, `seed` |
| `edit-animation-v2` | Même édition cohérente sur 2-16 frames (≤ 64 px : 16 ; 65-80 : 9 ; 81-256 : 4) | `description`, `frames` [@frame…], `image_size`, `no_background`, `target_palette`, `seed` |
| `vfx` | Effet animé par l'artiste Pixellab (si on ne veut pas `vfx_workbench`) | `description`, `sprite` (@img, ≤ 512, GIF ou bande + `sprite_frames`), `artist` lite\|pro, `game_pack`, `effect_id`+`conversation` pour modifier. Coût lite 1, pro 6-8 (sprite ≤ 128) |
| `generate-with-style-v2` | Nouveaux assets dans le style de 1-4 images (taille = celle des styles, ≤ 512) | `style_images`, `description`, `style_description`, `no_background`, `target_palette` |
| `animate-with-text-v3` | Comme `animate_image` + `drift_threshold` (anti-scintillement couleur), `enhance_prompt` | `first_frame` (@img), `last_frame`, `action`, `frame_count` 4-16 pair, `no_background` |
| `generate-8-rotations-v3` | 8 rotations d'une image sans créer de personnage | `first_frame` (@img), `description`, `no_background` |
| `image-to-pixelart-pro` | Image/photo/rendu → pixel art, taille auto | `image` (@img), `description`, `target_palette` |
| `remove-background` | Détourage (≤ 400² d'aire) | `image` (@img), `image_size` (@size), `background_removal_task` simple\|complex, `text` |
| `estimate-skeleton` | Keypoints COCO-18 pour `animate_with_skeleton_v3` (0.1) | `image` (@img) |

Résultat : `GET /background-jobs/{id}` → `status` processing\|completed\|failed, `last_response` (images base64, ou `files` pour vfx), `usage`. Coût Pro ≈ 10-25 gén. selon la taille de la grille (comme `create_image_pro`) : le lire dans `usage` / annoncer avant tout lot. Erreurs : 401 token, 402 solde, 422 paramètres (lire `detail`), 429 concurrence (attendre la fin d'un job).
