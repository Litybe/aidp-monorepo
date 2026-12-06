---
id: M-325
kind: lesson
status: active
route: code
paths:
- Assets/Scripts/Combat/HitStop.cs
- Assets/Scripts/Camera/ShakeCameraManager.cs
tags:
- unity
- combat
- feel
- playtest
refs:
- session:ba8188a5-eef0-41c3-a4f6-c0e0602cdd78
confidence: 0.7
evidence: 1
created: 2026-12-02T11:45:47Z
updated: 2026-12-02T11:45:47Z
---

# Vérifier en jeu que les effets de feedback sont visibles

Des effets de feel combat (hit-stop, shake caméra) ont été mergés sans être visibles en jeu : seule la vitesse des animations d'attaque changeait. Après une modification de feedback, vérifier visuellement en Play chaque effet, pas seulement les tests unitaires.
