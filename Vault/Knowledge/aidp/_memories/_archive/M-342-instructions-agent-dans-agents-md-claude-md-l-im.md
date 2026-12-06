---
id: M-342
kind: decision
status: archived
route: doc
paths:
- AGENTS.md
- CLAUDE.md
tags:
- agents
- docs
- multi-llm
refs:
- session:0992a78d-e1e1-466e-8ba6-da6e1160acc0
confidence: 0.9
evidence: 1
created: 2026-12-02T19:37:12Z
updated: 2026-12-06T18:10:46Z
---

# Instructions agent dans AGENTS.md, CLAUDE.md l'importe

Les instructions agent sont dans AGENTS.md. CLAUDE.md y renvoie par import, pour que Gemini et les autres agents lisent le même fichier que Claude. Pourquoi : l'utilisateur veut une source unique pour tous les LLM.
