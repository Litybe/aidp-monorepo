---
id: M-334
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- claude-code
- freellmapi
- powershell
- env-vars
refs:
- session:4699150d-7a25-4020-8ea3-1a09ae2f6133
confidence: 0.7
evidence: 1
created: 2026-12-02T16:41:18Z
updated: 2026-12-06T18:10:46Z
---

# Claude Code via FreeLLMAPI : ANTHROPIC_AUTH_TOKEN, pas ANTHROPIC_API_KEY

Pour lancer Claude Code sur FreeLLMAPI, definir ANTHROPIC_BASE_URL=http://127.0.0.1:31415 et ANTHROPIC_AUTH_TOKEN (cle copiee depuis FreeLLMAPI), dans une fenetre PowerShell dediee. Avec ANTHROPIC_API_KEY, Claude Code refuse de demarrer. Si /login est demande ou si le modele reste Anthropic, ANTHROPIC_BASE_URL n'est pas pris en compte. Les variables ne valent que pour cette fenetre.
