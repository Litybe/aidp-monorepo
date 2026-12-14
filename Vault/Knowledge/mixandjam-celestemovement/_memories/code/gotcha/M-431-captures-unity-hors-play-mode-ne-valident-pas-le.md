---
id: M-431
kind: gotcha
status: active
route: code
paths: []
tags:
- unity
- playmode
- test
refs:
- session:79f0c738-e8c1-40cb-8dc0-9c79ffaf0577
confidence: 0.7
evidence: 1
created: 2026-12-05T17:07:45Z
updated: 2026-12-05T17:07:45Z
---

# Captures Unity hors Play Mode ne valident pas le comportement

Des captures de prefabs posés hors partie ne prouvent ni le timing, ni les flips, ni l'alignement en jeu. Il faut un test en Play Mode avant de juger un comportement animé. Pourquoi : la PR des projectiles du bûcheron a été mergée sur ces seules captures, et ces points restaient à vérifier.
