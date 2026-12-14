---
id: M-32
kind: lesson
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:15Z
updated: 2026-11-09T22:21:15Z
---

# PixelHood art: the delivered sprite must always be the Pixellab render; Aseprite is only for the reference and minor...

In the PixelHood art pipelines, the delivered sprite is always the Pixellab render. Aseprite only draws the reference given to Pixellab and fixes minor defects (colours, stray pixels, format). A fix stage never redraws or replaces the sprite, and this overrides any « Méthode », grid or `draw_grid` written in an issue.

**Why:** on 2026-11-08 the user found the fix stages had replaced the Pixellab renders by hand-drawn grids (12 busts matched only 13-61 %). They pay for Pixellab and find its renders the best.

**How to apply:** check any art change against `D:/AIDP/skill/scripts/pixellab_fid...
