---
type: note
domain: tooling
tags: [pixellab, prompt, constraints, palette, frames]
agents: [pixel-art-director, pixel-artist, pixel-animator, pixel-reviewer]
status: active
importance: 0.85
updated: 2026-11-11
source: skill:pixellab
---

# Pixellab : écrire les prompts et faire respecter les contraintes dures

## Règle de fond

Pixellab ne suit pas une contrainte écrite dans le texte. Chaque contrainte dure (taille, nombre de couleurs, palette, nombre de frames, ancre, amplitude) passe par un **paramètre** quand il existe, sinon par un **post-traitement mesuré**. Le texte ne décrit que l'apparence (création) ou le mouvement (animation).

## Écrire la description (création)

Anglais, 1 à 3 phrases, une seule entité, formulations positives.

- Ordre : sujet + matière, couleurs dominantes, silhouette, pose, style ("clean pixel art, 1px dark outline, 3-tone shading, top-left light").
- Dire l'orientation en clair : "in side profile facing right".
- Jamais de négation ("no 3/4 view") : ignorée ou effet inverse.
- Jamais de chiffre de format (taille, nombre de couleurs, nombre de frames) dans le texte.
- Pas de décor pour un sprite, pas de "realistic", "4k", ni d'adjectifs vagues ("cool", "epic").
- Bon exemple : "rusty iron longsword with a leather-wrapped grip and a small ruby pommel, diagonal blade, clean pixel art, 1px dark outline, 3-tone shading, top-left light".

## Écrire l'action (animation)

Animation (`action_description`) : description cinématique (geste et rythme, orientation caméra, mouvement centré, « Static camera, completely locked-off shot. », « Maintain the crisp 2D pixel art aesthetic, thick outlines, flat colors, and the strict original perspective throughout the entire fluid animation. »). Modèle complet validé : skill `pixellab`, `references/validated-workflow.md`.

## Table des contraintes

| Contrainte | Ce qui la fait respecter | Ce qui ne marche pas |
|---|---|---|
| Nombre de couleurs, palette | `palette=[hex...]` + `max_colors` sur `create_character_pro_flash` (10 et 13 couleurs mesurées, 0 hors palette) | `create_character(mode="v3")` refuse palette et max_colors (39 couleurs mesurées) ; "16 colours" dans le texte |
| Palette après animation | `reduce_colors` de TOUTES les frames en un appel avec `palette_image_url` (0,1 gén.) | compter sur la palette du sprite source (la sortie v3 brute portait 20 et 26 couleurs dont 7 et 16 hors palette) |
| Canevas exact | taille native à la création, puis recadrage fixe de l'animation (`anim_fit.py fit`) | "32x32" dans le texte ; un recadrage différent par frame |
| Vue de profil | `view="side"` + "in side profile facing right" + rotation `east` | `view="side"` seul avec v3 (aspect 3/4) |
| Proportions non chibi | `style_image` = sprite de référence aux bonnes proportions + `usage_description` | `proportions` (ignoré), adjectifs |
| Nombre de frames | `frame_count` en `mode="v3"` + `keep_first_frame=false` | template `breathing-idle` (4 frames fixes) |
| Pieds fixes | non garanti ("feet planted" a suffi dans 3 essais) : mesurer | |
| Amplitude (1 px) | non contrôlable par texte ("by one pixel" a donné 1 px puis 4 px) : mesurer `top_dy_max` | |
| Boucle sans saut | non garanti : mesurer `loop_jump`, regarder le GIF | `end_frame` (cible, pas une frame collée) |

## Recette personnage + animation sous contraintes

1. `create_character_pro_flash` avec description profil, `width/height` natifs, `view="side"`, `palette` + `max_colors=16`, `seed` noté, `style_image` (si une référence existe) et `style_options.color_palette=false` quand la palette est imposée.
2. `animate_character(mode="v3", directions=["east"], frame_count=N, keep_first_frame=false, animation_name=...)`.
3. `reduce_colors` de toutes les frames en un seul appel.
4. `anim_fit.py fit <frames> --size WxH --palette ... --max-colors 16 --max-dy 1 --ms 150` : recadre toutes les frames avec la même boîte (pieds sur la dernière ligne, centré) et rend des flags : `too_many_colors`, `off_palette`, `partial_alpha`, `frozen`, `over_amplitude`, `anchor_moves`, `duplicate_frames`, `touches_top`, `loop_jump`.

Aucun flag signifie que les contraintes de format sont tenues ; le regard sur le GIF reste nécessaire (visage déformé, objet inventé).

## Résultats mesurés (benchmark)

Un idle v3 de 6 frames avec palette imposée et `reduce_colors` donne 13 couleurs et aucun flag ; skeleton-v3 `idle` à 32 px donne une animation figée avec une tache parasite devant le visage. Avec une image de référence, regarder chaque frame : un bras tendu inventé et une tête déformée sont apparus.
