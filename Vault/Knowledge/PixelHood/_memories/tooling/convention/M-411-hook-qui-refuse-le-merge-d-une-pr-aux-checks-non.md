---
id: M-411
kind: convention
status: active
route: tooling
paths:
- .claude/hooks/block_red_merge.py
- .claude/settings.json
tags:
- ci
- merge
- hook
- checks
refs:
- session:1de10598-ce52-40f7-a266-6b117014a941
confidence: 0.9
evidence: 1
created: 2026-12-04T15:03:43Z
updated: 2026-12-04T15:03:43Z
---

# Hook qui refuse le merge d'une PR aux checks non verts

Un hook (.claude/hooks/block_red_merge.py, branche dans .claude/settings.json) bloque le merge d'une PR dont les checks ne sont pas verts. Demande de l'utilisateur pour eviter qu'une PR rouge soit mergee a nouveau. Ne pas merger une PR tant que ses checks ne sont pas verts.
