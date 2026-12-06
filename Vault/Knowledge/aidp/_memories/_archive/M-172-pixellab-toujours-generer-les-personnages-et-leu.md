---
id: M-172
kind: convention
status: archived
route: art
paths: []
tags:
- pixellab
- v3
- animation
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
confidence: 0.9
evidence: 1
created: 2026-11-19T18:21:40Z
updated: 2026-12-06T18:10:46Z
---

# Pixellab : toujours générer les personnages et leurs animations en mode V3

Portée : les PERSONNAGES et leurs ANIMATIONS. Création : `create_character(mode="v3", view="side", n_directions=4, reference_image_url=ref du perso de face)`, sans concept/style/palette. Animation : `animate_character(mode="v3")` standard, `keep_first_frame=false`, description courte et simple (voir M-173). Jamais skeleton-v3, template ni pixminimax pour les personnages. Pourquoi : meilleur rendu et coût plus bas.

Hors portée : tilesets, images libres, items et UI gardent leurs outils Pro (`create_image_pro`, `create_sidescroller_tileset(mode="pro")`, `create_object_pro_flash`...).
