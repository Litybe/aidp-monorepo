---
id: M-410
kind: convention
status: archived
route: tooling
paths: []
tags:
- uwt
- golden
- unity
- worktree
refs:
- session:a040079d-256e-40ed-ace1-bec864994e34
confidence: 0.7
evidence: 1
created: 2026-12-04T11:29:46Z
updated: 2026-12-06T18:10:46Z
---

# Régénérer le golden uwt après un merge sur main

Les nouveaux worktrees Unity partent du golden uwt. Après un pull ou un merge sur main, le refaire (environ 26 s pour 56 973 fichiers) pour que les nouveaux worktrees démarrent à jour.
