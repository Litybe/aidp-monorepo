---
id: M-150
kind: gotcha
status: active
route: art
paths: []
tags:
- pixellab
- animation
- v3
- frames
refs:
- session:c9c29484-eb07-4303-9108-c6bde77282b3
confidence: 0.7
evidence: 1
created: 2026-11-18T19:45:46Z
updated: 2026-12-07T21:46:12Z
---

# Animation v3 : au moins 4 frames générées

L'API v3 exige au moins 4 frames par animation. Pour un tag de moins de 4 frames utile, générer 4 frames et n'en garder que le nombre voulu (ex. ladderIdle : 4 générées, 2 gardées), toujours avec `keep_first_frame=false`.
