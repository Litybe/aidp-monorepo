---
id: M-9
kind: lesson
status: archived
paths: []
tags: []
refs:
- issue:GH-258
- run:20261109-143306-0704
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:04Z
updated: 2026-11-09T20:17:06Z
---

# Après création d'un sprite Aseprite, les réglages d'import Unity par défaut (PPU 100, Bilinear, compression, Multiple...

Un sprite UI exporté depuis Aseprite arrive dans Unity avec des réglages par défaut qui ne suivent pas le canon (Single, 16 PPU, filtre Point, sans compression, pivot center). Vérifier le .meta après le premier import et corriger avant de fusionner. Sources : Assets/Sprites/UI/Dialogue/dialogue_frame.png.meta, GH-258.

**Why:** sur GH-258 les quatre champs ont été trouvés faux à l'import ; sans relecture, la boîte de dialogue aurait eu un mauvais échelle et un filtrage flou.

**How to apply:** pour tout nouveau sprite UI ou pixel art, relire spriteMode, spritePixelsToUnits, filterMode, text...
