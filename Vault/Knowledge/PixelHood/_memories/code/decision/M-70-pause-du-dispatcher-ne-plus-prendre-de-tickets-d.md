---
id: M-70
kind: decision
status: active
route: code
paths:
- D:\AIDP\src\aidp\crates\aidp-gateway\src\dispatcher.rs
tags:
- dispatcher
- pause
- daemon
- studio
refs:
- session:90f4613d-491a-424b-8865-c6071f738215
confidence: 0.7
evidence: 1
created: 2026-11-12T19:30:14Z
updated: 2026-11-12T19:30:14Z
---

# Pause du dispatcher : ne plus prendre de tickets dev ni bug

En pause, le dispatcher ne prend plus de nouveaux tickets dev ni bug. Les sondes, le ménage des sessions orphelines et la lane test des tickets déjà commencés continuent de tourner. Avant, il sautait tout le tick, ce qui bloquait aussi le lancement des tests. Le bouton « Pause du flow » du Studio est distinct de « Pause du dispatcher » : ne pas les confondre.
