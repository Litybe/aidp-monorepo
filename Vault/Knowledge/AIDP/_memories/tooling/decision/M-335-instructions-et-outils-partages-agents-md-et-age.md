---
id: M-335
kind: decision
status: active
route: tooling
paths:
- ~/.agents/skills
- ~/.agents/mcp.json
- ~/.claude/skills
- AGENTS.md
- CLAUDE.md
tags:
- skills
- mcp
- agy
- setup
- agents
- docs
- multi-llm
refs:
- session:0992a78d-e1e1-466e-8ba6-da6e1160acc0
confidence: 0.9
evidence: 2
supersedes: M-342
created: 2026-12-02T18:04:02Z
updated: 2026-12-20T13:46:29Z
---

# Instructions et outils partagés : AGENTS.md et ~/.agents

Regrouper skills et config MCP dans ~/.agents (skills/, mcp.json) pour tous les LLM (Claude, Gemini/agy). Mettre les instructions dans AGENTS.md, importé par CLAUDE.md.
