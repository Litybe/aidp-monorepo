---
id: M-53
kind: convention
status: superseded
route: tooling
paths:
- claude/agent
- C:/Users/Litybe/.claude/skills/ponytail/SKILL.md
tags:
- agents
- skills
- install
- aidp
refs:
- session:56cc92cd-9077-4543-bc0e-69adeb0ef65d
confidence: 0.7
evidence: 1
created: 2026-11-12T15:34:16Z
updated: 2026-12-13T20:46:39Z
---

# Agents de dev dans ~/.claude/agents : installer pour aidp et les sessions Claude normales

Les agents Claude de dev vivent dans `~/.claude/agents` (C:\Users\Litybe\.claude\agents), hors du repo (cf. M-100), et non plus à l'ancien emplacement. Lors d'une installation de skill ou d'agent, la cible couvre à la fois les agents aidp et les sessions Claude normales. Pourquoi : c'est la demande explicite de l'utilisateur, et l'ancien emplacement ne doit plus être utilisé.
