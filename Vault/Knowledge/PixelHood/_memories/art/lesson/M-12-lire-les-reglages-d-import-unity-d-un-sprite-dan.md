---
id: M-12
kind: lesson
status: active
route: art
paths: []
tags: []
refs:
- issue:GH-269
- run:20261109-155214-fbe4
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-10T07:34:25Z
---

# Lire les réglages d'import Unity d'un sprite dans son .meta sans Unity

Quand Unity n'est pas disponible, les réglages d'import d'un PNG se lisent dans <png>.meta par regex : spriteMode 1 = Single, spritePixelsToUnits = PPU, filterMode 0 = Point, enableMipMap 0 = mipmaps off, textureCompression 0 = None (répété par plateforme), spritePivot 0.5/0.5 = center, spriteBorder à 0 = vide. Les valeurs sont numériques : ne pas les lire comme des libellés. Vérifié sur bust_aiguille.png.meta (GH-269).
