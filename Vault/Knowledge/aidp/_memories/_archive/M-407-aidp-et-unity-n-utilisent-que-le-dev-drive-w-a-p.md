---
id: M-407
kind: decision
status: archived
route: tooling
paths:
- src/aidp-launcher/src/config.rs
- src/aidp/crates/aidp-gateway/src/worktrees.rs
tags:
- dev-drive
- worktree
- cache
- unity
refs:
- session:a040079d-256e-40ed-ace1-bec864994e34
confidence: 0.9
evidence: 1
created: 2026-12-04T11:29:45Z
updated: 2026-12-06T18:10:46Z
---

# AIDP et Unity n'utilisent que le Dev Drive W: à partir de maintenant

Décision de l'utilisateur : les worktrees, caches et builds AIDP/Unity doivent partir de W: et non plus des autres disques. Les racines autorisées du launcher et AIDP_WORKTREE_ROOT pointent donc sur W:. Ne pas réintroduire C: ou D: pour ces chemins.
