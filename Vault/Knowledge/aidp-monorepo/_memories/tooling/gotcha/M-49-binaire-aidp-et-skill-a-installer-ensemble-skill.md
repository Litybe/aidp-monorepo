---
id: M-49
kind: gotcha
status: active
route: tooling
paths: []
tags:
- aidp
- skill_compat
- bootstrap
- flow-actions
refs:
- session:8b7c52f1-b16d-4237-bc0c-58ab8dcfeddc
confidence: 0.7
evidence: 1
created: 2026-11-12T14:53:45Z
updated: 2026-12-07T21:46:12Z
---

# Binaire aidp et skill à installer ensemble (skill_compat)

Une action de flow ajoutée au gateway (ex. gh.pr_comment) demande un binaire plus récent que le skill qui l'utilise. Sans installation du binaire (bootstrap.ps1 depuis src\aidp, build release), aidp doctor signale skill_compat en rouge et les flows qui appellent l'action échouent avec une action inconnue. Merger le binaire, l'installer, puis seulement utiliser le skill.
