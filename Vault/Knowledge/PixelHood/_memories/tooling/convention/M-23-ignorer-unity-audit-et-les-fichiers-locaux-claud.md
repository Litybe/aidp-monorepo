---
id: M-23
kind: convention
status: active
route: tooling
paths:
- .gitignore
- .unity-audit/
- .claude/settings.local.json
tags:
- gitignore
- claude
- audit
refs:
- session:3a503fdc-56dc-4dee-b649-29e4ef153848
confidence: 0.9
evidence: 1
created: 2026-11-09T22:08:41Z
updated: 2026-11-09T22:08:41Z
---

# Ignorer .unity-audit/ et les fichiers locaux Claude dans git

Le dossier .unity-audit/ et .claude/settings.local.json doivent rester hors du depot (gitignore). Ne pas les committer ; les garder locaux.
