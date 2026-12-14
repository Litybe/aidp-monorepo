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
updated: 2026-12-13T20:46:41Z
---

# Après merge à CI verte : pull main, rebuild seulement sur demande

Quand la CI est verte, merger la PR, puis faire un pull de main en local. Ne pas s'arrêter après le merge. Pas de rebuild des repos sans demande explicite (M-194). Daemon : le redémarrer interrompt les flows en cours, donc toujours demander avant. Signaler que le daemon tourne encore sur l'ancien code tant qu'il n'est pas redémarré. Pourquoi : rebuild et redémarrage seulement sur demande.
