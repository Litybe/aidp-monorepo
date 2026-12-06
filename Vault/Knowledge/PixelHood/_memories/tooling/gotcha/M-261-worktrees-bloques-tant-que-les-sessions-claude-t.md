---
id: M-261
kind: gotcha
status: active
route: tooling
paths: []
tags:
- worktree
- session
- git
refs:
- session:49be279a-9b4c-453f-afba-6cd04cfe64e0
confidence: 0.7
evidence: 1
created: 2026-11-30T19:53:28Z
updated: 2026-11-30T19:53:28Z
---

# Worktrees bloqués tant que les sessions Claude tournent

On ne peut pas supprimer les worktrees d'une session tant que cette session est active. Il faut d'abord arrêter ou archiver les sessions, puis supprimer les worktrees. Sans cet ordre, la suppression échoue même si le contenu est déjà fusionné dans main.
