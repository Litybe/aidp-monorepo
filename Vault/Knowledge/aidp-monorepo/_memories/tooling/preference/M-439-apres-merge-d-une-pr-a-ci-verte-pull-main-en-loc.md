---
id: M-439
kind: preference
status: active
route: tooling
paths: []
tags:
- git
- merge
- build
- workflow
refs:
- session:0a8dabb9-2f1d-4e70-915d-673b491d11cb
confidence: 0.9
evidence: 1
created: 2026-12-05T20:14:53Z
updated: 2026-12-07T21:46:12Z
---

# Après merge d'une PR à CI verte : pull main en local puis rebuild

Quand la CI est verte, merger la PR, puis faire un pull de main en local et reconstruire les différents repos AIDP. L'utilisateur l'a demandé explicitement. Ne pas s'arrêter après le merge.

Excepté le daemon : le redémarrer interrompt les flows en cours, donc toujours demander avant de redémarrer le daemon ou le desk. Signaler dans le compte rendu que le daemon tourne encore sur l'ancien code tant qu'il n'est pas redémarré.
