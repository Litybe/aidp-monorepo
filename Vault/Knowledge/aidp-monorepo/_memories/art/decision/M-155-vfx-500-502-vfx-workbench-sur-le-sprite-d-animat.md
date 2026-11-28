---
id: M-155
kind: decision
status: active
route: art
paths: []
tags:
- vfx
- vfx_workbench
- issues-500-502
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
confidence: 0.9
evidence: 1
created: 2026-11-18T19:58:26Z
updated: 2026-11-25T16:13:20Z
---

# VFX 500-502 : vfx_workbench sur le sprite d'animation de base

Chaque effet est construit avec vfx_workbench de Pixellab, sur l'animation où il apparaît, et réutilise ce sprite. Exporter uniquement l'effet (export --part) calé sur les frames. L'animation de base sert de support et n'est pas livrée. La retouche se limite au recadrage du canevas.
Réutiliser les sprites d'animation déjà générés : l'effet s'ajoute sur le sprite de base, sans regénérer l'animation (cohérence visuelle et coût Pixellab).
