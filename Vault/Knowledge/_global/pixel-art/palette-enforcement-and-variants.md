---
type: note
domain: pixel-art
tags: [palette, legend, quantize, color-variants, skins]
agents: [pixel-artist, pixel-fixer, pixel-reviewer, pixel-art-director]
status: active
importance: 0.7
updated: 2026-11-11
source: skill:pixel-palette
---

# Imposer une palette et fabriquer des variantes de couleur

## Quand une palette est imposée

Quand le profil projet, un fichier ou un preset impose une palette, elle devient la loi du sprite. Procédure : charger la palette (`palette_get`, `palette_presets`, profil projet), classer les couleurs en ramps par teinte et valeur et écrire un tableau des rôles (contour, peau ombre, peau base...), la charger dans le sprite (`palette_load`), puis construire une fois pour toutes la **légende** de `draw_grid`.

- La légende associe un caractère à une couleur de façon mnémotechnique : `o` contour, `s S` peau, `h H` cheveux. Ne jamais écrire un hex hors de cette légende.
- Garder la légende dans un `legend.json` à côté et la réutiliser dans tous les `draw_grid` / `read_grid` pour que les caractères restent stables.
- Sans profil Unity, `snapToPalette` vaut `false` : les hex sont écrits tels quels, donc rester dans la palette soi-même.

## Contrôle et correction hors palette

| Outil | Usage |
|---|---|
| `lint` (`offPalette`, `paletteFile`) | liste les pixels hors palette avec coordonnées |
| `sprite_stats` (`outOfPalette`) | comptage des couleurs |
| `palette_sync` | aligner plusieurs sprites sur la palette |
| `color_quantize {palette}` | remap au plus proche (RGB seulement), puis retouche manuelle des zones dégradées |

Palette trop pauvre pour un besoin (pas de couleur de peau) : composer avec les couleurs existantes (une ramp peut sauter entre teintes : brun, orange, jaune pâle) ; ne jamais ajouter une couleur sans accord de l'utilisateur.

## Variantes de couleur (skins, ennemis, équipes)

Pour décliner un sprite (ennemi d'une autre couleur, équipe, skin) : dupliquer le calque ou le fichier, puis `color_remap {mappings:[{from,to}]}` en remappant **une ramp complète vers une ramp complète** (même nombre de tons, même ordre de valeur). Vérifier que la valeur (clair/sombre) est conservée sinon la lisibilité change. Une variante de couleur ne remplace pas un design : deux ennemis différents ont deux silhouettes différentes.

## Pièges

- `color_quantize` et `color_remap` exigent un sprite en mode RGB ; `color_adjust` refuse l'indexé.
- Un `color_adjust` sur un sprite palettisé sort de la palette : re-quantifier ensuite.
- Fusionner les couleurs proches avec `color_remap` quand `lint similarColors` les signale.
- Les tons intermédiaires d'anti-aliasing et de sub-pixel doivent exister dans la palette.

## Aperçu de palette

Pour valider visuellement une palette, créer un fichier d'aperçu avec une ligne de cases 4x4 par ramp (opérations `rect`), puis `preview`. Sauvegarder au format voulu avec `palette_save` (.gpl, .hex).
