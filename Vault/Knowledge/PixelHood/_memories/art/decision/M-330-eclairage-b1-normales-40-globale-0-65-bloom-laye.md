---
id: M-330
kind: decision
status: active
route: art
paths:
- Assets/Scripts/Game/Lighting/Editor/LightingRigMenu.cs
tags:
- lighting
- normal-map
- player
- bloom
- vfx
- sorting-layer
- global-light
- settings
refs:
- session:9b1d3554-83fd-4136-913f-40dd6b357b7e
confidence: 0.9
evidence: 5
supersedes: M-321
created: 2026-12-02T14:48:51Z
updated: 2026-12-20T13:46:29Z
---

# Éclairage B1 : normales 40%, globale 0.65, bloom, layer

Atténuer les normal maps du joueur à 40 %. Globale B1 à 0,65 (D25 révisée). Centraliser intensités dans PixelHood/Réglages lumière. Plafonner émission bloom à 1. Vérifier que la sorting layer Player (uint) est éclairée.
