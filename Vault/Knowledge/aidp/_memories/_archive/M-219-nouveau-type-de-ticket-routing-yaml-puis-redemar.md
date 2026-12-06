---
id: M-219
kind: gotcha
status: archived
route: tooling
paths:
- gateway/routing.yaml
tags:
- audio
- routing
- daemon
- restart
refs:
- session:add36dc6-b15a-4585-80a4-b7c9cdf9f96b
confidence: 0.7
evidence: 1
created: 2026-11-27T10:14:24Z
updated: 2026-12-06T18:10:46Z
---

# Nouveau type de ticket : routing.yaml puis redémarrage du daemon

Après avoir ajouté un type de ticket dans gateway/routing.yaml, les issues audio apparaissaient marquées `code` sur le board. Il faut ensuite redémarrer le daemon pour que la modification soit prise en compte. Le rebuild n'a pas été nécessaire. Observé une fois, cause probable : pas d'entrée de routage pour le type.
