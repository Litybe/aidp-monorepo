---
id: M-161
kind: decision
status: archived
route: code
paths: []
tags:
- sessions
- transcripts
- entrypoint
refs:
- session:46f41a32-6a78-4fa3-b950-9c7f78825b53
confidence: 0.9
evidence: 1
created: 2026-11-19T15:46:10Z
updated: 2026-11-19T17:21:47Z
---

# Sessions Claude : filtrer sur entrypoint, masquer sdk-cli

Liste des sessions Claude : afficher entrypoint cli et claude-desktop, ne jamais afficher sdk-cli (headless : claude -p, SDK, pipelines aidp). Masquer aussi les transcripts sidechain (subagents), sinon ils gonflent la liste. Raison : 2661 fichiers claude-desktop et 752 sdk-cli sur les transcripts locaux, 22 cli seulement.
