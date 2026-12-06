---
id: M-335
kind: decision
status: archived
route: tooling
paths:
- ~/.agents/skills
- ~/.agents/mcp.json
- ~/.claude/skills
tags:
- skills
- mcp
- agy
- setup
refs:
- session:0992a78d-e1e1-466e-8ba6-da6e1160acc0
confidence: 0.9
evidence: 1
created: 2026-12-02T18:04:02Z
updated: 2026-12-06T18:10:46Z
---

# Skills et MCP partagés dans ~/.agents pour tous les LLM

Les skills et la config MCP sont regroupés dans ~/.agents (skills/ et mcp.json) pour que Claude, Gemini (agy) et les futurs fournisseurs lisent au même endroit, sans redéfinir les MCP pour chaque LLM. ~/.claude/skills ne contient que des liens vers ~/.agents/skills ; le dossier synced géré par Claude n'est pas touché.
