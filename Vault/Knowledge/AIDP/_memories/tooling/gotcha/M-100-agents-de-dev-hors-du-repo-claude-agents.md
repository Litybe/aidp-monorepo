---
id: M-100
kind: gotcha
status: active
route: tooling
paths:
- C:\Users\Litybe\.claude\agents
- claude/agent
- C:/Users/Litybe/.claude/skills/ponytail/SKILL.md
tags:
- agents
- config
- skills
- install
- aidp
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
- session:56cc92cd-9077-4543-bc0e-69adeb0ef65d
confidence: 0.7
evidence: 2
supersedes: M-53
created: 2026-11-16T11:07:42Z
updated: 2026-12-13T20:46:39Z
---

# Agents de dev hors du repo (~/.claude/agents)

Les 4 fichiers agents situés dans C:\Users\Litybe\.claude\agents ne sont pas copiés dans le repo AIDP. Une modification de ces agents ne part pas dans une PR et doit être suivie à part. Installer une skill ou un agent : la cible couvre les agents aidp et les sessions Claude normales. L'ancien emplacement ne doit plus être utilisé. Pourquoi : demande explicite de l'utilisateur.
