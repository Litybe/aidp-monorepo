---
id: M-192
kind: decision
status: archived
route: code
paths:
- src/aidp-desk/src/pages/sessions.rs
tags:
- desk
- sessions
- worktree
refs:
- session:8e6acd14-37f3-4d80-b3a5-44104245d933
confidence: 0.9
evidence: 1
created: 2026-11-20T18:59:33Z
updated: 2026-11-25T16:13:20Z
---

# Sessions de .claude/worktrees rattachées au repo racine

Les sessions dont le chemin passe par .claude (ex. D:\AIDP\.claude\worktrees\aidp-desk-redesign-cff5bd) doivent être regroupées sous le projet de leur repo racine (AIDP), et non affichées comme projets séparés. Raison : l'affichage Desk doit refléter le projet réel, pas le dossier de worktree.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-190.
