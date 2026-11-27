---
type: note
domain: tooling
tags: [pixellab, tools, cost, policy, style-anchor]
agents: [pixel-art-director, pixel-artist, pixel-animator]
status: active
importance: 0.8
updated: 2026-11-24
source: skill:pixellab
---

# Pixellab : choix du meilleur outil, politique de coût et cohérence de style

## Politique "meilleur rendu d'abord"

Pixellab (MCP `mcp__pixellab__*` et API REST v2) génère du pixel art par IA. La politique de production :

1. Toujours le modèle le plus récent et le mieux noté du tableau ci-dessous ; jamais les modèles legacy (standard, pixflux, bitforge, animate-with-text v1/v2) sauf demande explicite.
2. Le coût est débité à la fin (un échec est gratuit, `cancel_job` avant la fin est gratuit). Devis gratuit : `get_pro_flash_capabilities(operation, width, height, n_directions)` ; le reçu de soumission (`cost: N generations`) fait foi.
3. Annoncer le coût et attendre l'accord avant un appel de 15 générations ou plus ou un lot cumulé de 30 ou plus. `get_balance` avant chaque lot. Jamais `confirm_cost=true` sans accord explicite.
4. **Cohérence de style** : fixer UNE ancre de style (premier asset validé via `source_image_id`, `style_image`, `style_character_id`, `style_object_id`), la palette du projet et la même `view`, puis les réutiliser sur tous les appels du lot.
5. Images en entrée par référence (`https`, `upload:<id>`, `job:<id>`, `character:<id>:<dir>`, `object:<id>:<dir>`) plutôt que base64 (tronqué par le client MCP).
6. Asynchrone : soumettre les jobs indépendants d'affilée puis `wait_for_jobs(timeout_seconds <= 540, min_finished=N)` ; pas de sleep ni de polling manuel.
7. Relire avant de livrer : `get_*` puis `pixelart_workbench` (`inspect`, `score`, `lint`, gratuits), viser un score de 85 ou plus. Corriger par édition ciblée plutôt que relancer à l'aveugle ; relancer avec un autre `seed` si raté global.

## Meilleur outil par besoin

La règle « uniquement V3 » vaut pour les personnages et leurs animations ; items, UI, tilesets et images libres gardent leurs outils Pro.

| Besoin | Outil par défaut | Coût indicatif |
|---|---|---|
| Sprite d'item (1 vue) | `create_object_pro_flash(n_directions=1)` | 5-9 |
| Item 8 directions | `create_object_pro_flash(n_directions=8)` | 6-17 |
| Animation d'item | `animate_object(mode="v3")` | ceil(w*h*frames/65536) |
| Sprite de personnage | `create_character(mode="v3", view="side", n_directions=4, reference_image_url=ref de face)` (règle de l'utilisateur ; Pro et Pro Flash interdits pour les personnages) | 1-2 (Pro Flash, non utilisé : 6-8) |
| Animation de personnage | `animate_character(mode="v3")` v3 standard uniquement (règle de l'utilisateur 2026-11-18, jamais skeleton-v3, template ni pixminimax) | 1 par direction à 32 px |
| Élément UI 192 px ou plus | `create_ui_asset` | 10-25 |
| Élément UI 16-190 px | REST `generate-ui-v2` | |
| Tileset platformer | `create_sidescroller_tileset(mode="pro")` | 15 / 25 |
| Tileset top-down | `create_topdown_tileset(mode="pro")` | 15 / 25 |
| Image libre, décor, parallax | `create_image_pro` | 10-25 |
| Retouche | `edit_image_pro_flash` / `inpaint_image_pro_flash` | 5-9 |
| Nettoyage | `correct_pixelart`, `reduce_colors` | 0,1 |
| Outils gratuits | `pixelart_workbench`, `vfx_workbench`, opérations de map | 0 |

## Outils gratuits utiles

`pixelart_workbench` : `lint`, `inspect`, `score`, `compare`, `measure`, `shade`, `selout`, `repair`, `cluster`, `split`, `join`, `scale`, `extract-palette`, `edit`, `draw`. `vfx_workbench` : effets animés (`start --sprite <ref>`, `add_part`, `render`, `export --game-pack`). Aide : `search_help(tool=...)` (gratuit).

## Quota

Avant tout : `get_balance`. Un plan épuisé retombe sur un bonus quotidien puis refuse avant mise en file. Les clés et jetons ne s'affichent jamais et ne se copient jamais dans une note ni un log. Demander confirmation à l'utilisateur avant tout changement de compte.

## Coût réel

Le reçu peut sous-estimer (Pro Flash, non utilisé pour les personnages) : un personnage Pro Flash 32x32 annoncé à 6 générations a débité environ 8 à 11. Prévoir une marge dans `max_cost` et mesurer le solde avant et après chaque lot.

## Comptes et niveaux

Certaines opérations (rooms, découpe de mobilier) exigent un niveau d'abonnement supérieur : vérifier la disponibilité avant de planifier.
