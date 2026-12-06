---
id: M-391
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- claude-code
- freellmapi
- providers
refs:
- session:0bd9b4d4-9309-4f2d-9f5c-b04002c4fe2b
confidence: 0.9
evidence: 1
created: 2026-12-03T18:32:02Z
updated: 2026-12-06T18:10:46Z
---

# Un modèle qui se dit Claude n'est pas forcément Claude

Via Claude Code, le modèle derrière un provider gratuit (FreeLLMAPI) répond qu'il est Claude, car Claude Code envoie ses propres instructions d'identité. Pour savoir qui répond, vérifier le compteur d'usage du proxy FreeLLMAPI, pas la réponse du modèle. Vérifié : une requête test a fait passer le compteur de 6 à 7.
