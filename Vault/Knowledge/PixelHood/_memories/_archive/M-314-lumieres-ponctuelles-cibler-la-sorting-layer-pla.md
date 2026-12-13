---
id: M-314
kind: gotcha
status: superseded
route: code
paths:
- Assets/Scripts/Game/Lighting/Editor/LightingRigMenu.cs
tags:
- lighting
- sorting-layer
refs:
- session:9b1d3554-83fd-4136-913f-40dd6b357b7e
confidence: 0.7
evidence: 1
created: 2026-12-02T00:57:59Z
updated: 2026-12-12T10:27:52Z
---

# Lumières ponctuelles : cibler la sorting layer Player (D21)

Bug D21 : les lumières ponctuelles n'éclairaient pas la sorting layer Player. Lors de la création ou de la modification de lumières ponctuelles, vérifier qu'elles éclairent bien la layer Player.
