# Personnages — sprites et animations

Directions : 4 = south, west, east, north ; 8 = + south-east, north-east, north-west, south-west. **South = face caméra.** Platformer : `view="side"` partout (perso, tilesets, objets) ; seules `east` (et `west`, ou flip X dans Unity) servent.

## 1. Créer un personnage

### Depuis du texte — défaut : `create_character_pro_flash`
Image Pro Flash + 8 rotations V3 (le meilleur couple actuel).
```
create_character_pro_flash(
  description="young knight, silver plate armour, blue cape, short brown hair, clean pixel art, 1px dark outline",
  name="Knight",
  view="side",                       # "low top-down" (déf.), "high top-down", "side"
  width=48, height=48,               # ×4 ; natifs : 24, 32, 32x48, 48, 64, 96x64, 96, 128 ; custom 16-256 (beta)
  template_id="mannequin",           # quadrupède : bear|cat|dog|horse|lion
  palette=<Rosy 42>, palette_name="Rosy 42",
  style_image={"source_image_id": "<perso validé>", "usage_description": "same art style, outline and shading"},
  style_options={"color_palette": true, "outline": true, "detail": true, "shading": true},
  seed=<int>)
```
- Coût total 8 dir. : 6 (16-88 px), 7 (92-96), 8 (100-128), 9-17 au-delà. Devis : `get_pro_flash_capabilities(operation="character", width, height)`.
- Toujours passer `palette` + `max_colors` : la palette est alors respectée dès la sortie (10 et 13 couleurs mesurées à 32 px, 0 hors palette). Sans eux, couleurs quasi identiques (cf. items.md §Finition). Vérifier `score` sur la rotation south avant d'animer.
- Side-view : `view="side"` + "in side profile facing right" dans la description, puis utiliser la rotation `east` (profil quasi strict). `create_character(mode="v3")` depuis du texte donne un aspect 3/4 et refuse `palette`/`max_colors` (39 couleurs mesurées) : ne pas l'utiliser pour un asset à format imposé.
- Proportions : `proportions` est ignoré. Pour un personnage non chibi, passer un sprite de référence en `style_image` (un 32x32 dessiné main tient en data URL) avec `usage_description="same body proportions, pose, side profile facing right, outline and shading style"` et `style_options.color_palette=false` quand une palette est imposée. Effet de bord vu : détail inventé (bras tendu tenant un objet) — regarder la rotation avant d'animer.
- Coût réel : le reçu annonce 6 à 32 px, le solde baisse d'environ 8 à 11. Mesurer `get_balance` avant/après.
- Réutiliser une image déjà faite (`source_image_id` / `first_frame_url`) → seule la rotation est facturée (1 gén. à 48 px).
- Pipeline idéal pour un casting cohérent : explorer le design avec `create_image_pro` (16 candidats à 64 px, 10 gén.) → choisir → `create_character_pro_flash(first_frame_url=<candidat>)`.

### Depuis un sprite existant (dessiné à la main / Aseprite) — `create_character(mode="v3")`
```
create_character(mode="v3", description="…", reference_image_url="upload:<id>",  # sprite FACE caméra (south), ≤ 256²
                 n_directions=4|8, direction_images={"east": "upload:<id>"},     # directions déjà dessinées, gardées telles quelles
                 view="side", outline="single color black outline", detail="high detail")
```
- Coût ceil(w·h·8/65536) (64x64 → 1). Toutes les directions fournies = import 0.25.
- Une référence de 3/4 décale TOUTES les directions de 45° : la remettre de face d'abord.

### Depuis un concept art (dessin, peinture, photo, n'importe quel angle) — `create_character(mode="pro")`
`create_character(mode="pro", description, concept_image_url=…, size ≤ 128, style_character_id=<perso 8 dir>)` : 10/15/25 gén. (≤ 85 / ≤ 113 / ≤ 128 px), toujours 8 directions. Alternative : `image_to_pixelart_pro_flash` (6) puis v3 avec référence.

### Variantes / états (armure, blessé, assis, arme en main)
`create_character_state(character_id, edit_description="holding a flaming sword", state_name="Fire Sword", use_color_palette_from_reference=true, override_width/height si l'ajout dépasse)` : 10/15/25 pour toutes les directions.
Reskin d'animations existantes : `transfer_outfit(frame_urls=[…], reference_image_url=<même perso rhabillé>)` 10-25.

### Portrait / dialogue
`create_portrait_character(image_url=<sprite>, direction="character_to_portrait", result_size=64|128)` 10/15 → `set_character_portrait(character_id, from_job_id)` → `create_vocal_animation(character_id, mood, viseme_count=7)` ~3 → `create_talking_gif` / `get_lip_sync` (gratuits).

## 2. Animer un personnage

Soumettre toutes les animations dès la création (pas besoin d'attendre la fin du perso). Toujours `animation_name` = nom attendu par le projet.

| Cas | Appel | Coût / dir. |
|---|---|---|
| Action nommée (marche, course, saut, coup, mort…) dont le template a le nombre de frames voulu — **défaut** | `animate_character(character_id, template_animation_id=<id>, mode="skeleton-v3", directions=["east"], animation_name="Run")` | 3 (2 pour lead-jab) — identité et couleurs stables (beta) |
| Même, budget serré | `mode="template"` (+ `ai_freedom` 0-900) | 1 jusqu'à ~92 px |
| **Idle, respiration, mouvement subtil, ou nombre de frames imposé** | `mode="v3", action_description="stands perfectly still with feet planted, chest and head rise and fall slightly while breathing, cape sways gently with a delay", frame_count=<N pair 4-16>, keep_first_frame=false, directions=["east"]` puis `reduce_colors` de toutes les frames + `anim_fit.py fit` | 1 à 32 px × 6 frames ; ceil(canvas²·frames/65536) (64 px × 8 = 1 ; 96 px ≈ 3) |
| Mouvement libre précis (combo, chorégraphie) | `mode="skeleton-v3"` sans template : 1er appel gratuit avec `action_description` (1-6 mots, pas plus) → instructions ; puis `move=[{"name":"slash","frames":[1,5]},{"name":"hop_back","frames":[6,8]}]` ou `poses` | 2-4 |
| Clip long (> 16 frames, 4-40 ×4) | `mode="pixminimax", action_description, frame_count, subject_description, initial_pose` | 64 px : 8 fr = 1, 40 fr = 6 |
| Interpolation entre deux poses | `mode="v3", end_frame_url=…` (+ `custom_start_frame_url`) | idem v3 |

Templates humanoïdes (frames) : `breathing-idle` (4), `fight-stance-idle-8-frames` (8), `walking-4-frames` (4), `walking-6-frames` (6), `walking-8-frames` (8), `walk` (6), `running-4-frames` (4), `running-6-frames` (6), `running-8-frames` (8), `jumping-1` (9), `jumping-2` (8), `two-footed-jump` (7), `running-jump` (8), `running-slide` (6), `crouching` (5), `crouched-walking` (6), `backflip` (10), `front-flip` (6), `lead-jab` (3), `cross-punch` (6), `high-kick` (7), `roundhouse-kick` (7), `flying-kick` (6), `hurricane-kick` (4), `leg-sweep` (7), `surprise-uppercut` (7), `fireball` (6), `throw-object` (7), `taking-punch` (6), `falling-back-death` (7), `getting-up` (5), `picking-up` (5), `drinking` (6), `pushing` (6), `pull-heavy-object` (6), `sad-walk` (8), `scary-walk` (8) (+ variantes walking-2…10).
Correspondances : hurt/hit → `taking-punch` ; death → `falling-back-death` ; dash/dodge → `running-slide` ; cast → `fireball`. `hurt`, `dashing`, `casting`, `shooting` n'existent pas (refusés). Quadrupèdes : liste via `get_character`.
Moves skeleton-v3 humanoïdes (71) : idle, walk, run, sneak, jump, leap, fall_back, fall_forward, get_up, dodge_roll, dodge_side, hop_back, climb, slash, stab, chop, bash, rising_cut, punch, kick, uppercut, shoot, shoot_bow, throw, cast, cast_down, block, guard, hit, dazed, power_up, charge, crouch, kneel, … (liste complète dans la description de `animate_character`).

Pièges :
- Modes custom (v3, pixminimax) : UNE direction par appel ; si l'utilisateur n'a pas dit laquelle, demander.
- Compléter un groupe : `animation_group_id` + `animation_name` identique (sinon le groupe paraît renommé).
- v3 stocke la frame de référence en frame 0 (frame_count + 1) sauf `keep_first_frame=false` — pour une boucle, la retirer.
- Canevas > ~92 px : template facturé par lots ; v3 : w·h·frames ≤ 8·256·256.
- Idle : `breathing-idle` = 4 frames fixes. `skeleton-v3` custom `move={"name":"idle","energy":0.6}` à 32 px = animation figée (1 à 7 px changés par frame) + tache parasite devant le visage : utiliser `mode="v3"`.
- v3 redessine chaque frame : la sortie brute sort de la palette (20 et 26 couleurs mesurées, 7 et 16 hors palette) → `reduce_colors` systématique, toutes les frames en un appel.
- Le canevas d'animation est plus grand que le sprite (32 px → 40 à 48, annoncé au reçu `canvas:`) : `python D:/AIDP/skill/art/pixellab-aidp/scripts/anim_fit.py fit <frames> --size 32x32 --out <dir> --palette <palette> --max-colors 16 --max-dy 1` recadre toutes les frames avec la même boîte (pieds sur la dernière ligne, centré) et mesure.
- L'amplitude ne se règle pas par le texte ("by one pixel" → 1 px ou 4 px selon l'essai). Flag `over_amplitude` ou `touches_top` → un nouvel essai, sinon correction Aseprite (`anim_offset`, `cel_copy`).
- Détail : `references/constraints.md`.

## 3. Contrôle et export
`get_character(character_id)` → statut, `[group: …]`, URLs. Planche inline gratuite : `pixelart_workbench(["inspect","character:<id>:east:<animation>"])` ; plusieurs anims : `["join", ref1, ref2, "--as", "rows"]`. Lint/score, puis téléchargement `/mcp/characters/{id}/spritesheet` (row 0 = rotations, puis une ligne par animation-direction, `pivot: cell-center`) ou `/download` (frames séparées `animations/<name>/<dir>/frame_000.png`).
Retouche d'une frame : `inpaint_image_pro_flash` (5) puis `save_to_asset(image="job:<id>", target="character:<id>:east:<group id>")`. Retouche de toutes les frames : REST `edit-animation-v2`.
