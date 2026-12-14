---
id: M-215
kind: fact
status: active
route: tooling
paths:
- skill/agents/audio-director.md
- skill/agents/audio-producer.md
- routing.yaml
tags:
- audio
- pipeline
- aidp
- setup
refs:
- session:add36dc6-b15a-4585-80a4-b7c9cdf9f96b
confidence: 0.7
evidence: 1
created: 2026-11-26T19:15:20Z
updated: 2026-12-13T20:46:41Z
---

# Activer la pipeline audio après merge

Pour activer la pipeline audio : copier skill/agents/audio-director.md et audio-producer.md dans ~/.claude/agents/, ajouter { route: audio, flow: game-audio } dans routing.yaml du repo du jeu, lancer `aidp gh labels-migrate` pour créer le label route:audio, puis pull main en local. Rebuild du daemon et du desktop seulement sur demande (M-194).
