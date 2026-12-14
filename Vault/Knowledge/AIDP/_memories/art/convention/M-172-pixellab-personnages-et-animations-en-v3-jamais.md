---
id: M-172
kind: convention
status: active
route: art
paths:
- skill/templates/pixelart.yaml
- skill/templates/art-produce.yaml
tags:
- pixellab
- v3
- animation
- ticket-498
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
confidence: 0.9
evidence: 2
supersedes: M-148
created: 2026-11-19T18:21:40Z
updated: 2026-12-13T20:46:40Z
---

# Pixellab : personnages et animations en V3, jamais skeleton

Portée : les PERSONNAGES et leurs ANIMATIONS. Création : `create_character(mode="v3", view="side", n_directions=4, reference_image_url=ref du perso de face)`, sans concept/style/palette. Animation : `animate_character(mode="v3")` standard, `keep_first_frame=false`, description courte (voir M-173). Jamais skeleton-v3, template ni pixminimax pour les personnages. Incident (M-148, ticket 498) : sprites trop simples en skeleton v3. Hors portée : tilesets, items, UI gardent leurs outils Pro. Pourquoi : meilleur rendu, coût plus bas.
