---
id: M-148
kind: incident
status: superseded
route: art
paths:
- skill/templates/pixelart.yaml
- skill/templates/art-produce.yaml
tags:
- pixellab
- ticket-498
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
confidence: 0.7
evidence: 1
created: 2026-11-18T19:03:07Z
updated: 2026-12-13T20:46:40Z
---

# Sprites pixelart trop simples : pipeline animée en skeleton v3

Les sprites de la pipeline art étaient très basiques et semblaient ne pas utiliser Pixellab (ticket 498). Cause observée : la pipeline animait avec le v3 skeleton. Passer au v3 standard et à la création v3 depuis la référence.
