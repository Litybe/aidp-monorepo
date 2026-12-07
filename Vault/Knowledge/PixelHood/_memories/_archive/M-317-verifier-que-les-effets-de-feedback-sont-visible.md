---
id: M-317
kind: lesson
status: superseded
route: code
paths:
- Assets/Scripts/Combat/HitStop.cs
- Assets/Scripts/Camera/ShakeCameraManager.cs
- Assets/Scripts/Tests/Editor/DamageFeedbackRulesTests.cs
tags:
- combat
- feedback
- playtest
- verification
refs:
- session:ba8188a5-eef0-41c3-a4f6-c0e0602cdd78
confidence: 0.7
evidence: 1
created: 2026-12-02T10:42:32Z
updated: 2026-12-06T20:41:34Z
---

# Vérifier que les effets de feedback sont visibles en jeu

Des effets de ressenti de combat ajoutés (caméra, gel d'image, etc.) n'étaient pas perceptibles en jeu : seule la vitesse des animations d'attaque l'était. Avant de annoncer un feedback comme livré, vérifier qu'il est visible et déclenché pendant le jeu, pas seulement compilé ou testé unitairement.
