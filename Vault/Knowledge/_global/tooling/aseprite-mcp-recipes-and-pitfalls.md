---
type: note
domain: tooling
tags: [aseprite, mcp, draw_grid, preview, pitfalls]
agents: [pixel-artist, pixel-animator, pixel-fixer, pixel-reviewer]
status: active
importance: 0.8
updated: 2026-11-24
source: skill:pixel-art
---

# Aseprite MCP : choix des outils, recettes et pièges

## Conventions

Tous les outils s'appellent `mcp__aseprite__<nom>`. Les frames sont numérotées à partir de 1 ; les coordonnées sont en pixels canevas, (0,0) en haut à gauche. Chaque outil d'édition sauvegarde le `.aseprite`. Les chemins sont relatifs à la racine du workspace (donnée par `health`, `config.workspaceRoot`) et ne peuvent pas en sortir. Démarrer par `health` puis `project_profile` (dossier, palette maîtresse, tailles, noms de tags), puis `sprite_inspect` avant toute édition. Les erreurs renvoient `{code, message, hint}` : lire le hint, corriger l'argument, rappeler.

## Choisir l'outil de dessin

| Besoin | Outil |
|---|---|
| Sprite jusqu'à 64x64 ou zone précise | `draw_grid` (rows + legend), méthode par défaut |
| Formes géométriques, aplats, lignes longues | `draw` avec plusieurs `ops` dans un seul appel |
| Changer une couleur partout | `draw` op `replace_color` (une frame) ou `color_remap` (plage de frames) |
| Superposer une pièce sans effacer | `draw_grid` `mode:"overlay"` |
| Lire l'état pour l'éditer | `read_grid` avec la même légende |
| Valeurs exactes | `pixels_read` |

`draw_grid` en mode `replace` (défaut) : les `.` effacent. Pour un patch partiel, utiliser `origin` + `overlay`. Toujours un appel = un lot (un `draw` avec 30 ops, pas 30 `draw`).

## Recettes

- Nouveau sprite : `sprite_create {path, width, height, palette?}`, renommer le calque initial (`layer_update`), ajouter `_ref` / `fx` (`_` = ignoré à l'export).
- Dessiner et regarder : `draw_grid`, puis `preview {scale:auto, grid:true}` pour un petit sprite, `preview {scale:3, background:"#2b2b3a"}` pour la lisibilité sur fond de jeu.
- Contour : op `outline` (mode outside, matrice cross) agit sur le calque ciblé ; sur un calque vide il ne fait rien.
- Animation : `anim_create_cycle`, `anim_offset`, `anim_tween`, `preview` en `strip`, `onion`, `diff`, `anim_audit`.
- Couleurs : `palette_ramp`, `palette_set`, `palette_save`, `color_remap`, `color_quantize`, `lint` (`offPalette`).
- Tileset : `tileset_create`, `tile_draw`, `tilemap_set`, `preview`, `tileset_export`.
- Unity : `unity_validate` (chaque finding nomme l'outil qui corrige), `export {target:"sheet"|"gif"|"png", preset:"unity"}`, `slice_set` (`pivot`, `hitbox`), `pivot_to_unity`.

## Pièges

- **Cels liés** : dessiner sur un cel lié dessine sur toutes ses frames (`linkedFrames`). `anim_create_cycle` et `frame_add copyFrom` font des copies indépendantes ; `anim_propagate link:true` crée des liens.
- `anim_offset` est relatif : ne pas le rejouer après une erreur, calculer le motif inverse.
- Unity ne joue que les tags `forward` : `anim_unfold` déplie un ping-pong.
- Modification externe du fichier : refus ; `force:true` seulement si l'utilisateur confirme.
- `snapToPalette` vaut `false` sans profil Unity : rester dans sa palette soi-même.
- `color_quantize` et `color_remap` : sprite RGB seulement ; `color_adjust` refuse l'indexé.
- `preview` limite à 1568 px de côté : réduire le scale ou découper par `from/to`.
- `outline` et `fill` agissent sur le calque ciblé, pas sur le composite.

## Lire un aperçu

Les images sont agrandies en nearest. Juger dans l'ordre : silhouette et pose, lumière cohérente, lignes (marches régulières, doubles), bruit (pixels isolés), animation (`strip` pour les poses, `onion` pour l'arc, `diff` pour détecter un pop). Formuler ensuite les défauts concrets avec coordonnées ; la review ne corrige jamais automatiquement : après approbation humaine, tous les défauts majeurs se corrigent en une seule passe, puis re-revue.

## Outil texte grid_tool

Les petits sprites se manipulent en grilles de caractères : flip, shift d'une zone, stamp d'une pièce (`.` transparent), outline, diff entre frames, recolor, conversion JSON pour `draw_grid`. `shift` laisse des `.` à l'ancien emplacement : lire le diff et reboucher les trous. Garder la légende (caractère vers couleur) dans un `legend.json` partagé.

## Fichiers

Un sprite = un `.aseprite` par entité (toutes ses animations en tags), nom en minuscules (`slime.aseprite`), calques préfixés `_` ignorés à l'export.
