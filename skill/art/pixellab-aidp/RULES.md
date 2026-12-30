> Conventions AIDP pour Pixellab, déplacées du skill ~/.claude/skills/pixellab le 2026-11-24. La génération passe par le skill `pixellab-pip` ; en cas de conflit, ces conventions et la politique du stage gagnent.
---
name: pixellab
description: Génère du pixel art de qualité maximale avec Pixellab (MCP mcp__pixellab__* + API REST v2 Pro) - sprites et animations d'items, personnages (4/8 directions, side-view), éléments UI et leurs animations, tilesets (sidescroller, top-down, iso) et leurs animations, aide à la création de maps (Pixellab maps, LDtk). Toujours le modèle le plus récent et le mieux noté. Contient aussi la rotation du token API. À utiliser pour toute génération IA de sprite/item/icône/personnage/animation/UI/tileset/map via Pixellab, ou quand l'utilisateur dit "change le secret pixellab", "quota pixellab atteint", "rotate pixellab".
---

# Pixellab — qualité maximale

Compte : abonnement **Tier 1 (Pixel Apprentice)**, 2000 générations/mois (reset le 5 du mois) + bonus quotidien (+5/nuit, max 20). Outils Pro autorisés (Tier 1+). `create_room` / `cut_out_room_furniture` exigent Tier 2 → indisponibles.

Deux accès, même token :
- **MCP** `pixellab` (`mcp__pixellab__<outil>`, schémas via ToolSearch `pixellab`) — voie par défaut.
- **REST v2** `https://api.pixellab.ai/v2` via `scripts/pixellab_api.py` — uniquement pour les endpoints Pro absents du MCP (UI < 192 px, interpolation, édition d'animation, VFX Pro) et l'upload de fichiers locaux. Voir `references/api-rest.md`.

Docs sources : https://api.pixellab.ai/mcp/docs (MCP), https://api.pixellab.ai/v2/llms.txt (+ `/v2/openapi.json`). En cas de doute sur un paramètre : charger le schéma de l'outil (ToolSearch) ou `search_help` — la description live d'un outil prime sur ce skill.

## Palette par défaut : Rosy 42

Toute génération utilise **Rosy 42** (https://lospec.com/palette-list/rosy-42, 42 couleurs), sauf demande contraire. Fichiers dans `assets/` : `rosy-42.json` (tableau `colors` à passer tel quel), `.hex`, `.gpl` (Aseprite : `mcp__aseprite__palette_load`), `.png` (bande 42x1), `rosy-42.dataurl.txt` (data URL du PNG pour `palette_image_url` / `color_image_url`).

```
palette=["#21181b","#3b2027","#7d3833","#ab5130","#cf752b","#f0b541","#ffee83","#c8d45d","#63ab3f","#3b7d4f","#2f5753","#283540","#1b1f21","#2b2b45","#3a3f5e","#4c6885","#4fa4b8","#92e8c0","#f5ffe8","#dfe0e8","#a3a7c2","#686f99","#404973","#2c354d","#14182e","#4b1d52","#692464","#9c2a70","#cc2f7b","#ff5277","#ffc2a1","#ff8933","#e64539","#ad2f45","#781d4f","#4f1d4c","#291d2b","#3d2936","#52333f","#8f4d57","#bd6a62","#ffae70"], palette_name="Rosy 42"
```
- Outils qui prennent `palette` : la passer + `palette_name="Rosy 42"` (+ `max_colors` 8-16 pour un petit sprite). Sur `create_character`, `create_topdown_tileset`, `animate_object` : seulement avec `mode="pro"` → en v3/standard, post-traiter.
- Outils sans `palette` (`create_sidescroller_tileset`, `animate_object` v3, `animate_image*`, `animate_character`, `create_map_object`, `create_font`…) : post-traiter `reduce_colors(image_urls=[…], palette_image_url=<contenu de rosy-42.dataurl.txt>)` (0.1 ; toutes les frames d'une animation dans UN appel), puis `save_to_asset`. Les animations partent d'une image déjà en Rosy 42 → dérive faible.
- Data URL : toujours lire `assets/rosy-42.dataurl.txt` (`cut -c1-400 …`) et la coller telle quelle ; jamais de mémoire (base64 faux → "PNG could not be read").
- Remapper un asset animé existant (testé, score 73 → 95) : UN `reduce_colors` avec rotation + toutes les frames (`image_urls`, URLs de `get_object`) → `save_to_asset(image="job:<id>:0", target="object:<id>")` → `pixelart_workbench(["join","job:<id>:1",…,"job:<id>:N","--as","animation"])` → `save_to_asset(image=<id du join>, target="object:<id>:<dir>:<group id>")` (même nombre de frames exigé).
- `style_options.color_palette` / `style_copy` : désactiver la copie de couleurs quand une palette est donnée.
- REST : `"target_palette": {"colors": [...], "name": "Rosy 42"}`.

## Politique : meilleur rendu d'abord

0. **V3 prioritaire (Pro Flash limité aux poses clés statiques isolées).** Tout outil qui a un mode v3 s'appelle en v3 : `create_character(mode="v3")`, `animate_character(mode="v3"` ou `"skeleton-v3")`, `animate_object(mode="v3")`, `animate_image` (v3). Meilleur rendu et moins cher. Pas de Pro Flash, pro ou pixminimax pour les animations ni quand un chemin v3 existe ; **Pro Flash est autorisé uniquement pour une pose clé statique isolée** (`edit_image_pro_flash` depuis la base validée avec `use_color_palette_correction=true`), jamais pour les frames consécutives d'un cycle. Un sprite existant du sujet est la base : retouché/recoloré dans Aseprite, il devient la frame de départ (`custom_start_frame_url`, `reference_image_url`, `first_frame`). Sans équivalent v3 (tilesets, UI, item statique, retouche ciblée) : l'outil du tableau.
   **Workflow personnage validé par l'utilisateur** (recette exacte : `references/validated-workflow.md`, à lire avant tout personnage) : (1) `create_character(mode="v3", view="side", n_directions=4, reference_image_url=ref du perso de face)` (1-2 gén.), palette verrouillée à l'animation ou `create_character_state` pour une nouvelle pose ; (2) `animate_character(mode="v3")` standard, `directions=[<direction utile>]`, `custom_start_frame_url` = rotation de cette direction, `frame_count`, `keep_first_frame=true`, palette Rosy 42, description cinématique du modèle. Jamais skeleton-v3. Pas de ref du perso : la demander.
1. **Toujours le modèle le plus récent / le mieux noté** du tableau ci-dessous. Jamais `standard`, `pixflux`, `bitforge`, animate-with-text v1/v2, `/rotate` legacy, sauf demande explicite.
2. **Coût** : générations débitées à la FIN (échec = gratuit, `cancel_job` avant la fin = gratuit). Devis gratuit : `get_pro_flash_capabilities(operation=, width=, height=, n_directions=)` ; sinon le reçu de soumission (`cost: N generations`) fait foi.
3. **Annoncer le coût et attendre l'accord** avant un appel ≥ 15 gén. ou un lot ≥ 30 gén. cumulées. `get_balance` avant chaque lot. Jamais `confirm_cost=true` (animate_object pro) sans accord explicite.
4. **Cohérence de style** = l'essentiel du "meilleur rendu" : fixer UNE ancre de style (premier asset validé : `source_image_id` / `style_image` / `style_character_id` / `style_object_id`) + la palette Rosy 42 + la même `view`, puis les réutiliser sur tous les appels du lot.
5. **Images en entrée** : référence (`https`, `upload:<id>`, `job:<id>`, `character:<id>:<dir>`, `object:<id>:<dir>`, `gallery:<id>`) plutôt que base64 (tronqué par le client MCP). Fichier local → `python D:/AIDP/skill/art/pixellab-aidp/scripts/pixellab_api.py upload <png>` → `upload:<id>` (3 jours).
6. **Asynchrone** : chaque `create_*` / `animate_*` rend un ID ; soumettre les jobs indépendants d'affilée, puis `wait_for_jobs(timeout_seconds≤540, min_finished=N)` ; jamais de sleep/poll manuel.
7. **Relire avant de livrer** : `get_*` (aperçu inline) ou `pixelart_workbench(argv=["inspect", "<ref>"])`, puis `["score", "<ref>"]` / `["lint", "<ref>"]` (gratuits). Viser score ≥ 85. Couleurs quasi identiques (cas typique Pro Flash sans palette) → `reduce_colors` (0.1) + `save_to_asset` avant d'animer. Corriger (édition ciblée) plutôt que relancer à l'aveugle ; relancer avec un autre `seed` si raté global.
8. **Prompts** : anglais, concret, une seule entité, formulations positives ; matière, couleurs dominantes, silhouette, orientation en clair ("in side profile facing right"), style ("clean pixel art, 1px dark outline, 3-tone shading") ; pas de décor pour un sprite ; jamais de négation ni de chiffre de format dans le texte ; pour une animation (`action_description`) : suivre le modèle cinématique de `references/validated-workflow.md`.
9. **Contraintes dures** (taille, nombre de couleurs, palette, nombre de frames, ancre, amplitude) : jamais par le texte. Paramètre quand il existe (`width`/`height`, `palette` + `max_colors`, `frame_count`, `view`, `style_image`), sinon post-traitement mesuré (`reduce_colors` de toutes les frames, `scripts/anim_fit.py` pour le recadrage et les mesures). Recette testée et résultats : `references/constraints.md` — à lire avant tout asset à format imposé.

## Meilleur outil par besoin

| Besoin | Outil par défaut (meilleur) | Alternatives | Réf. |
|---|---|---|---|
| Sprite item (1 vue) | `create_object_pro_flash(n_directions=1)` 5-9 gén. | Set d'icônes cohérent : `create_1_direction_object(item_descriptions=[…])` 10 gén. ; variantes : `create_image_pro` (16-64 candidats) | items.md |
| Item 8 directions | `create_object_pro_flash(n_directions=8)` 6-17 | `create_8_direction_object(style_object_id)` 10-25 | items.md |
| Animation item | `animate_object(mode="v3")` | `animate_image_pixminimax` (> 16 frames), REST `interpolation-v2`, `vfx_workbench` (effets) | items.md |
| Sprite personnage | Recette validée : `create_character(mode="v3", view="side", reference_image_url=ref de face)` 1-2 gén. ; nouvelle pose : `create_character_state` 10 gén. | — | validated-workflow.md |
| Animation personnage | Recette validée : `animate_character(mode="v3")` standard, une direction, start frame = rotation, `keep_first_frame=true`, palette, description cinématique. Jamais skeleton-v3. | — | validated-workflow.md |
| Élément UI | Panneau/fenêtre ≥ 192 px : `create_ui_asset` 10-25 ; élément 16-190 px : REST `generate-ui-v2` | `create_image_pro(style_image)`, `create_font` | ui.md |
| Animation UI | `animate_image` (v3) / `animate_image_pixminimax` | États : `edit_image_pro_flash` ; transition : REST `interpolation-v2` ; brillance/particules : `vfx_workbench` | ui.md |
| Tileset platformer | `create_sidescroller_tileset(mode="pro")` 15/25 | chaîner `base_tile_id` | tilesets.md |
| Tileset top-down | `create_topdown_tileset(mode="pro")` 15/25 | iso/hex : `create_tiles_pro` ; chemins : `create_path_tiles` ; bâtiments : `create_building_kit` | tilesets.md |
| Animation tileset | Défilement / cycle seamless : `scripts/tile_anim.py` (gratuit, raccord garanti) | IA : `animate_image` sur mosaïque 3x3 + recadrage ; décor animé : objet + `animate_object` | tilesets.md |
| Aide création de map | LDtk (skills `map-create` / `ldtk`) + assets Pixellab | Top-down : `create_map` / `edit_map` / `place_map_object` / `view_map` (gratuits) ; props in situ : `create_map_object(background_image)` | maps.md |
| Image libre / décor / parallax | `create_image_pro` 10-25 (candidats) | `create_image_pro_flash` 5-9 (1 image, style_image) | tools.md |
| Retouche | `edit_image_pro_flash` / `inpaint_image_pro_flash` 5-9 | `edit_image` / `inpaint_image` 10-25, `correct_pixelart` 0.1, `reduce_colors` 0.1, `pixelart_workbench` (gratuit) | tools.md |

Fichiers `references/` : `items.md`, `characters.md`, `ui.md`, `tilesets.md`, `maps.md`, `api-rest.md`, `tools.md` (catalogue complet + coûts), `pro-standards.md` (seuils d'acceptation, défauts IA, prompts pro), `constraints.md` (faire respecter taille, palette, frames, ancre : recette testée). Lire celui du besoin avant de générer.

Scripts gratuits : `scripts/anim_fit.py` (recadrage fixe des frames d'animation au canevas imposé + mesures et flags : couleurs, hors palette, amplitude, ancre, animation figée, saut de boucle), `scripts/tile_anim.py` (animations de tuiles seamless).

Pipeline aidp legacy `pixelart` : agents `pixel-art-director` → `pixel-artist` → `pixel-animator` → `pixel-reviewer` → `pixel-fixer` (+ recheck) (dépôt `~/.claude/agents/`).

## Livraison dans un projet Unity

1. Télécharger (sans auth, l'UUID est la clé, base `https://api.pixellab.ai`) : `/mcp/characters/{id}/download` (ZIP tous états + `metadata.json`) ou `/spritesheet` (une planche + JSON) ; `/mcp/objects/{id}/download|spritesheet` ; `/mcp/tilesets/{id}/image?inline=true` + `/metadata` ; images : URL donnée par `get_image` ; résultats `pixelart_workbench` : `/mcp/pixel-tools/<id>/image.png` (`frames.png` si animé).
2. Ranger sous le dossier sprites du profil projet (`mcp__aseprite__project_profile`), noms d'animation selon la convention du projet (ex. `AnimationNameStructure` dans mixandjam-celestemovement).
3. Importer/valider dans Aseprite (`image_import`, `palette_get` pour la palette, `lint`, `unity_validate`, `export`) — skills `aseprite-retouche` (import, retouches, export) et `pixel-review` (contrôle).
4. Option éclairage 2D : `create_normal_map(image=<ref>, mode="lite", kind=...)` 0.1 gén. par appel (≤ 32 frames).

## Quota / token

Avant tout : `get_balance` (generations_remaining, generations_today, reset). Plan épuisé → bonus quotidien, puis refus avant mise en file (réserve insuffisante, "Operation failed"). Demander confirmation à l'utilisateur avant de basculer sur un autre token.

Rotation (tokens `pixl_...` lus dans `D:\CLAUDE_UNITY\pixellab-secret.json`, dans l'ordre ; le courant est marqué épuisé pour la journée) :

```bash
python D:/AIDP/skill/art/pixellab-aidp/scripts/rotate_secret.py            # bascule vers le token suivant
python D:/AIDP/skill/art/pixellab-aidp/scripts/rotate_secret.py --status   # courant / épuisés (masqués)
python D:/AIDP/skill/art/pixellab-aidp/scripts/rotate_secret.py --dry-run  # simulation
python D:/AIDP/skill/art/pixellab-aidp/scripts/rotate_secret.py --reset    # oublie les épuisés
```

Met à jour `headers.Authorization` (HTTP) ou `env.AUTH_HEADER` (stdio) dans `~/.claude.json`, sauvegarde `~/.claude.json.bak`. Redémarrer Claude Code ensuite (config MCP lue au démarrage). `pixellab_api.py` lit le même token. Ne jamais afficher un token en clair.
