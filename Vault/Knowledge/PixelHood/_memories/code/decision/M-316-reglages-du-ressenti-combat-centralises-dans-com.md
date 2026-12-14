---
id: M-316
kind: decision
status: active
route: code
paths:
- Assets/Resources/Combat/
- Assets/Scripts/Camera/ShakeCameraManager.cs
- Assets/Scripts/Combat/HitStop.cs
tags:
- combat
- settings
- scriptableobject
- unity
- feel
- tuning
refs:
- session:ba8188a5-eef0-41c3-a4f6-c0e0602cdd78
confidence: 0.9
evidence: 2
supersedes: M-323
created: 2026-12-02T10:42:32Z
updated: 2026-12-13T20:46:46Z
---

# Réglages du ressenti combat centralisés dans CombatFeelSettings

Les valeurs du ressenti de combat (impact ennemi, mort, coup reçu, attaque joueur, caméra, gel d'image, chiffres de dégâts) sont regroupées dans un asset CombatFeelSettings sous Assets/Resources/Combat/, classé par sections, relu à chaque utilisation, et ouvrable via le menu PixelHood/Réglages combat. Pourquoi : permettre de modifier les valeurs pendant le jeu et voir l'effet tout de suite.
