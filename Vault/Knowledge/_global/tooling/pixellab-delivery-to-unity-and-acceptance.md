---
type: note
domain: tooling
tags: [pixellab, unity, delivery, acceptance, quality-gate]
agents: [pixel-artist, pixel-reviewer, pixel-fixer, pixel-art-director]
status: active
importance: 0.75
updated: 2026-11-24
source: skill:pixellab
---

# Pixellab vers Unity : livraison, critères d'acceptation et ordre de travail pro

## Ordre de travail pro

brief (format, palette et ramps, lumière, plan d'animation) vers génération Pixellab (meilleur outil) vers verrouillage de palette vers import Aseprite vers revue chiffrée vers revue d'art sans correction automatique : demande d'approbation humaine avant tout fix, puis corrections manuelles (TOUS les défauts majeurs en une seule passe, après approbation) vers re-revue vers export Unity. Un asset ne part jamais sans revue.

## Critères d'acceptation (tous obligatoires)

| Axe | Seuil |
|---|---|
| Palette | 100 % des pixels opaques dans la palette projet ; alpha 0 ou 255 uniquement |
| Couleurs | 16 px : 8 au plus ; 24-32 px : 8-16 ; 48-64 px : 24 au plus ; tileset complet : 32 au plus ; aucune paire quasi identique |
| Score `pixelart_workbench score` | 85 ou plus, statique et par animation |
| Grille | 1 pixel logique = 1 pixel image ; aucun mixel ni redimensionnement non entier |
| Lisibilité | identifiable à 1x sur le fond de jeu, silhouette lisible en aplat |
| Lumière | source unique, haut-gauche par défaut, identique sur le set |
| Contour | un style par set, 1 px constant |
| Format | canevas, frames, durées, tags, pivot conformes au brief et au profil projet |
| Animation | boucle invisible, ancre stable, aucun scintillement, identité constante ; `anim_fit.py` sans flag |

## Téléchargement

Sans authentification (l'UUID est la clé, base `https://api.pixellab.ai`) : personnages `/mcp/characters/{id}/download` (ZIP de tous les états + `metadata.json`) ou `/spritesheet` (une planche + JSON) ; objets `/mcp/objects/{id}/download|spritesheet` ; tilesets `/mcp/tilesets/{id}/image?inline=true` + `/metadata` ; images par l'URL donnée par `get_image` ; résultats du workbench `/mcp/pixel-tools/<id>/image.png` (`frames.png` si animé).

## Intégration

1. Ranger sous le dossier sprites du profil projet (`project_profile`), avec les noms d'animation de la convention du projet.
2. Importer et valider dans Aseprite : `image_import`, `palette_get`, `lint`, `unity_validate`, `export`.
3. Option éclairage 2D : normal maps (`create_normal_map`).

## Outils de finition

Pour des fichiers locaux à passer à l'API : `upload` vers `upload:<id>` (valable 3 jours). Pour un asset animé existant à remapper vers la palette : un seul `reduce_colors` avec toutes les frames, `save_to_asset` vers l'objet, `pixelart_workbench join` pour recomposer l'animation, `save_to_asset` vers le groupe d'animation (même nombre de frames exigé). Test : score 73 vers 95.

## Défauts de l'IA à chercher

Bruit de couleurs, halo, mixels, boil, dérive d'identité, anatomie fondue, mauvaise orientation, échelle incohérente, canevas agrandi, animation figée, amplitude excessive, détail inventé (voir note des erreurs classiques). Corrections : `reduce_colors`, `correct_pixelart`, `unzoom_image`, inpaint ciblé, recopie de zones fixes, `anim_fit.py`.

## Sécurité

Jamais de jeton ou de clé API dans une note, un log ou un commit. La rotation de comptes est une opération de l'utilisateur, hors de ces notes.
