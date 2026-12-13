---
id: M-302
kind: gotcha
status: superseded
route: map
paths:
- Assets/MAP_LDTK/Map1.ldtk
tags:
- ldtk
- colliders
- perf
refs:
- session:53f7cd77-daf6-4ee9-88a4-c0f5c1dae2b2
confidence: 0.7
evidence: 1
created: 2026-12-01T21:10:17Z
updated: 2026-12-12T10:27:52Z
---

# PixelHood : réimporter Map1.ldtk après retrait des colliders vides

Le retrait des colliders de tuiles vides ne prend effet qu'après réimport de Assets/MAP_LDTK/Map1.ldtk. Sans réimport, les colliders vides restent dans la scène et le gain de perf est absent, même si le code est correct.
