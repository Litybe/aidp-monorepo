---
id: M-190
kind: decision
status: archived
route: code
paths:
- src/aidp-desk/src/pages/sessions.rs
tags:
- aidp-desk
- sessions
- worktree
refs:
- session:8e6acd14-37f3-4d80-b3a5-44104245d933
confidence: 0.9
evidence: 1
created: 2026-11-20T15:28:05Z
updated: 2026-12-06T18:10:46Z
---

# Sessions de worktree .claude regroupées sous le projet repo racine dans AIDP Desk

Toute session dont le cwd est sous un dossier .claude (ex. D:\AIDP\.claude\worktrees\...) doit apparaître sous le projet de son repo racine (AIDP), et non dans un groupe propre au worktree. Raison : demande explicite de l'utilisateur, pour une liste de sessions lisible par projet.

Cela couvre les chemins passant par `.claude/worktrees` (ex. D:\AIDP\.claude\worktrees\aidp-desk-redesign-cff5bd) : l'affichage du Desk doit refléter le projet réel, pas le dossier de worktree.
