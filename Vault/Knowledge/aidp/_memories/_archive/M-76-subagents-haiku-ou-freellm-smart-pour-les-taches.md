---
id: M-76
kind: preference
status: archived
route: tooling
paths: []
tags:
- subagents
- orchestration
- haiku
- delegation
refs:
- session:054ead7a-484d-4c09-9d17-277a5b4a222b
- session:6e724820-d69b-46e4-930a-9dae4dd8ec82
confidence: 0.9
evidence: 2
created: 2026-11-13T22:14:16Z
updated: 2026-12-06T18:10:59Z
---

# Subagents : Haiku ou FreeLLM smart pour les tâches simples, Sonnet/Hydrogen low pour le complexe

Tâches simples (lecture, recherche de code ou web, git, copie de fichiers, lancement de tests cargo) : subagents Haiku low ou FreeLLM auto:smart. Écriture et correction de code et de tests : Sonnet low ou Hydrogen low. Opus réservé à la conception et à la planification (cf. M-33). L'agent principal garde l'orchestration. L'utilisateur veut aussi les skills caveman, ponytail et rtk. Règle globale : M-37 (projet _global).
