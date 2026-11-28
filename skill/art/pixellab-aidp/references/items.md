# Items — sprites et animations

## 1. Créer un sprite d'item

### Item unique (arme, potion, clé, pickup) — défaut
`create_object_pro_flash` (Pro Flash, modèle le plus récent ; l'objet est stocké et animable ensuite).

```
create_object_pro_flash(
  description="glowing red health potion in a round glass flask, cork stopper, clean pixel art, 1px dark outline",
  n_directions=1, view="side",            # "side" pour platformer, "low top-down"/"high top-down" sinon
  width=32, height=32,                    # ×4, 16-256 ; natifs : 24, 32, 32x48, 48, 64, 96x64, 96, 128
  palette=<Rosy 42>, palette_name="Rosy 42", # Rosy 42 (SKILL.md)
  style_image={"source_image_id": "<item validé>", "usage_description": "match outline, shading and palette"},
  style_options={"color_palette": true, "outline": true, "detail": true, "shading": true},
  seed=<int>)
```
- Coût n=1 : 5 gén. ≤ 96 px, 6 jusqu'à 208, 9 au-delà. `style_image` doit tenir DANS le canevas de sortie (recadrer, jamais redimensionner). Durée : 30 s à ~7 min selon la file.
- La première frame générée est TOUJOURS de face (south), quoi que dise la description. Item de profil / orienté : `create_image_pro_flash` d'abord, puis `create_object_pro_flash(source_image_id=<id>, n_directions=1)` (gratuit).
- Sans `palette`/`max_colors`, Pro Flash sort beaucoup de couleurs quasi identiques (test : 36 couleurs à 32 px, score 73). Toujours passer Rosy 42 (+ `max_colors` 12-16 à 32 px) ; sinon post-traiter (étape ci-dessous).
- Résultat : `get_object(object_id)` (aperçu), puis `pixelart_workbench(["inspect","object:<id>:unknown","--scale","10"])` et `["score", …]`.
- Le premier item validé devient l'ancre `style_image` de tous les suivants.

### Finition avant animation (obligatoire si score < 85)
1. `reduce_colors(image_urls=[<URL rotation de get_object>], palette_image_url=<assets/rosy-42.dataurl.txt>)` (0.1) — `num_colors` seulement hors palette imposée.
2. Vérifier : `pixelart_workbench(["compare", "object:<id>:unknown", "job:<job>"])` puis `["score","job:<job>"]` (test : 73 → 88).
3. `save_to_asset(image="job:<job>", target="object:<id>")` (gratuit, annulable) AVANT d'animer : les animations déjà faites gardent l'ancien rendu.
`pixelart_workbench repair` ne règle pas les couleurs quasi identiques.

### Set d'icônes cohérent (inventaire, loot, 10-64 items) — le plus rentable
`create_1_direction_object` génère une planche d'objets DISTINCTS dans un style commun.
```
create_1_direction_object(
  description="fantasy RPG inventory icons, clean pixel art, 1px outline",
  size=32,                                # ≤ 42 → 64 objets ; ≤ 85 → 16 ; ≤ 170 → 4 ; sinon 1
  item_descriptions=["iron sword", "wooden shield", "red potion", ...],  # ≤ nb d'objets ; les slots restants sont remplis par `description`
  view="sidescroller",                    # ou "top-down"
  style_images=[{"type":"base64","base64":"<ancre>","format":"png"}],   # [] = style par défaut ; max 8 si size ≤ 85
  palette=<Rosy 42>)
```
- Coût 10 ou 15 (16-32 px → 10 pour 64 icônes). Statut `review` → `get_object` montre les candidats → `select_object_frames(object_id, indices=[…], common_tag="icons")` (chaque index devient un objet) ou `dismiss_review`.

### Explorer des variantes d'un même item
`create_image_pro(description, width, height, no_background=true, reference_images=[{"url":…, "usage":"…"}], style_image_url, palette)` : 10 gén. pour 64 candidats à 16-32 px, 16 à 51-64 px, 4 à 86-170 px. Choisir, puis `save_to_asset(image="job:<id>:<index>", target="gallery:new")` ou s'en servir comme `first_frame_url` / `source_image_id` d'un objet Pro Flash (refacture seulement la rotation).

### Item 8 directions (prop pivotant, véhicule, top-down)
- `create_object_pro_flash(n_directions=8, …)` : 6 (16-88 px) … 17 (240-256). Devis : `get_pro_flash_capabilities(operation="object", width, height, n_directions=8)`.
- Série cohérente : `create_8_direction_object(description, size 24-168, style_object_id=<objet 8 dir validé>, palette)` 10/15/25.
- Depuis un dessin existant : `create_8_direction_object(reference_image_base64)` (props seulement, pas de perso).

### Variantes d'état (cassé, doré, ouvert)
`create_object_state(object_id, edit_description="cracked and broken", state_name="Broken", palette)` 10/15/25 pour tout l'objet.

## 2. Animer un item

| Cas | Outil | Notes |
|---|---|---|
| Item objet (flottement, rotation, ouverture de coffre, flamme de torche) | `animate_object(object_id, mode="v3", animation_description="…", frame_count=4-16 pair, keep_first_frame=false, display_name="Idle")` | Meilleure qualité ET moins cher que pro. Coût ceil(w·h·frames/65536) → 32x32×8 = 1 (~2-3 min). 1 direction : ne PAS passer `directions`. 8 directions : demander la direction à l'utilisateur. Testé : bob + liquide + reflet, 8 frames, boucle propre, score 91, palette stable. |
| Boucle parfaite | `keep_first_frame=false` + `end_frame_base64` = pose juste AVANT la pose de départ | Vérifier la jointure dernière→première frame. |
| Animation longue (> 16 frames) | `animate_image_pixminimax(first_frame_url=<URL de rotation donnée par get_object>, frame_count 4-40 ×4, description, view, subject_description)` | 64/128/256 px = paliers chers ; 68 ou 132 px ≈ 3× moins cher sur clip long. |
| Transformation A → B (coffre fermé → ouvert, gemme qui charge) | REST `interpolation-v2` (start/end, 16-128 px) ou `animate_image(first_frame, last_frame)` | cf. api-rest.md |
| Effet (brillance, étincelles, aura, pickup) | `vfx_workbench(argv=["start","--sprite","object:<id>:unknown"])` (gratuit) | Export = GIF + spritesheet + JSON ; `--game-pack` pour un ZIP par calque. |
| Animation déterministe (bob ±1 px, clignotement, cycle de couleurs) | `pixelart_workbench` (`describe animation`) ou Aseprite `anim_tween`/`anim_offset` | Gratuit, pixel-exact. |

Récupération : `get_object` (frames par animation, `[group: …]`) ; planche inline : `pixelart_workbench(["inspect","object:<id>:unknown:<group id>"])` ; téléchargement `/mcp/objects/{id}/spritesheet`.

Corriger des frames : `edit_image` (toutes les frames d'un coup, même édition, 10 gén. jusqu'à 256²) ou REST `edit-animation-v2` ; nettoyer : `correct_pixelart(image_urls=[…], strength=0.1)` ; palette commune : `reduce_colors(palette_image_url=…)`.
