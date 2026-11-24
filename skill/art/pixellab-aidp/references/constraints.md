# Contraintes dures — faire respecter un format à Pixellab

Source : benchmark du 2026-11-09 (chevalier side-view 32x32, idle 6 frames, 16 couleurs max, pieds fixes), 4 manches Pixellab, un essai par configuration. Les chiffres sont des mesures de ces essais, pas des garanties : la variance entre deux générations n'a pas été mesurée.

## Règle

Pixellab ne suit pas une contrainte écrite dans le texte. Chaque contrainte dure passe par un **paramètre**, sinon par un **post-traitement mesuré**. Le texte ne décrit que l'apparence (création) ou le mouvement (animation).

| Contrainte | Ce qui la fait respecter | Ce qui ne marche pas |
|---|---|---|
| Nombre de couleurs, palette | `palette=[hex…]` + `max_colors` sur `create_character_pro_flash` (sortie mesurée : 10 et 13 couleurs, 0 hors palette) | `create_character(mode="v3")` : refuse `palette` et `max_colors` (39 couleurs mesurées). "16 colours" dans le texte. |
| Palette après animation | `reduce_colors` de TOUTES les frames en UN appel avec `palette_image_url` (0.1 gén.). Obligatoire : la sortie brute de `animate_character` v3 portait 20 et 26 couleurs, dont 7 et 16 hors palette, à partir d'un sprite déjà sur la palette. | Compter sur la palette du sprite source. |
| Canevas exact | Taille native à la création (`width`/`height`), puis recadrage fixe de l'animation : `scripts/anim_fit.py fit`. L'animation est stockée sur un canevas plus grand (32 px → 40, 44 ou 48 selon l'essai) ; aucune option ne l'empêche. | "32x32" dans le texte. Un recadrage différent par frame (fait glisser l'ancre). |
| Vue de profil | `view="side"` + "in side profile facing right" dans la description + prendre la rotation `east`. Profil quasi strict obtenu en Pro Flash. | `view="side"` seul avec `create_character` v3 (aspect 3/4). Toute négation ("no 3/4 view"). |
| Proportions (non chibi) | `style_image` = sprite de référence aux bonnes proportions (un sprite 32x32 dessiné main passe en data URL), `usage_description` qui nomme ce qu'il faut reprendre. | `proportions` (ignoré en v3 et Pro Flash). Adjectifs dans le texte. |
| Nombre de frames | `frame_count` en `mode="v3"` + `keep_first_frame=false`. | Template `breathing-idle` (4 frames fixes). |
| Pieds fixes | Non garanti par le prompt ; "feet planted" a suffi dans les 3 essais v3 et skeleton-v3. Toujours mesurer (`anchor_rows_identical`). | — |
| Amplitude (1 px) | Non contrôlable par le texte : "by one pixel" a donné 1 px dans un essai et 4 px dans un autre. Mesurer `top_dy_max` ; au-delà du brief, retoucher dans Aseprite ou relancer une fois. | — |
| Boucle sans saut | Non garanti. Mesurer (`loop_jump`) et regarder le GIF. | `end_frame` : c'est une cible, pas une frame collée. |

## Écrire le texte

**`description` (création)** — anglais, 1 à 3 phrases, une seule entité, formulations positives uniquement.
- Ordre : sujet + matière, couleurs dominantes, silhouette, pose, style ("clean pixel art, 1px dark outline, 3-tone shading, top-left light" : guidage souple).
- Dire l'orientation en clair : "in side profile facing right".
- Jamais de négation : ignorée, ou effet inverse.
- Jamais de chiffre de format (taille, nombre de couleurs, nombre de frames) : ça va dans les paramètres.
- Pas de décor, pas de "realistic", "4k", adjectifs vagues.

**`action_description` (animation)** — le mouvement seul.
- D'abord ce qui reste immobile, puis la seule zone qui bouge, puis le mouvement secondaire : "stands perfectly still with feet planted, chest and head rise and fall slightly while breathing, cape and helmet plume sway gently with a delay".
- "idle" seul est trop vague.
- En `skeleton-v3` custom, le texte est limité à 1-6 mots : le mouvement secondaire ne peut pas y être décrit.

## Recette personnage + animation sous contraintes (testée)

```
create_character_pro_flash(
  description="<sujet> in side profile facing right, <matières et couleurs>, standing upright, clean pixel art, 1px dark outline, 3-tone shading, top-left light",
  width=32, height=32, view="side",
  palette=[…], palette_name="…", max_colors=16, seed=<noté>,
  style_image={"url": "<sprite de référence>", "usage_description": "same body proportions, pose, side profile facing right, outline and shading style"},   # si une référence existe
  style_options={"color_palette": false, "outline": true, "detail": true, "shading": true})   # palette imposée → pas de copie de couleurs

animate_character(character_id=<id>, mode="v3", directions=["east"],
  frame_count=6, keep_first_frame=false, animation_name="idle",
  action_description="stands perfectly still with feet planted, …")

reduce_colors(image_urls=[<les N frames>], palette_image_url=<data URL de la palette>)   # un seul appel

python D:/AIDP/skill/art/pixellab-aidp/scripts/anim_fit.py fit <frames réduites> --size 32x32 --out <dir> \
  --palette <palette> --max-colors 16 --max-dy 1 --ms 150
```

`anim_fit.py` écrit `frame_NNN.png`, `idle_sheet.png`, `idle.gif`, `report.json` et rend des `flags` : `too_many_colors`, `off_palette`, `partial_alpha`, `frozen`, `over_amplitude`, `anchor_moves`, `duplicate_frames`, `touches_top`, `loop_jump`. Aucun flag = contraintes de format tenues ; le regard sur le GIF reste nécessaire (visage déformé, objet inventé).

## Résultats mesurés

| Manche | Personnage | Animation | Couleurs | `top_dy_max` | px changés par transition | Flags |
|---|---|---|---|---|---|---|
| 1 | `create_character` v3, sans palette | v3 | 39 | 2 | 90-288 | too_many_colors, over_amplitude, anchor_moves |
| 2 | Pro Flash + palette | skeleton-v3 `move=idle, energy 0.6` | 13 | 0 | 1-7 | frozen |
| 3 | Pro Flash + palette | v3 + reduce_colors | 13 | 1 | 26-249 | aucun |
| 4 | Pro Flash + palette + `style_image` | v3 + reduce_colors | 10 | 4 | 83-212 | over_amplitude, touches_top |

- Manche 2 : animation presque figée, tache parasite devant le visage qui grandit de frame en frame, saut à la boucle. `skeleton-v3` custom `idle` à 32 px : à éviter.
- Manche 4 : la référence a donné les bonnes proportions, mais Pixellab a inventé un bras tendu tenant un objet et une frame a la tête déformée. Avec une référence, regarder chaque frame.
- `mode="v3"` est le seul des deux modes testés qui produit un idle vivant à 32 px avec le nombre de frames imposé.

## Coût observé

Pro Flash 32x32 : `estimated_generations: 6` au reçu, environ 8 à 11 débités (mesuré par `get_balance` avant/après ; l'écart n'est pas expliqué par les reçus). Animation v3 6 frames à 32 px : 1. `reduce_colors` : 0.1. Prévoir la marge dans `max_cost` et mesurer le solde avant et après chaque lot.
