---
id: M-442
kind: gotcha
status: active
route: tooling
paths:
- .github/workflows/pr-checks.yml
tags:
- ci
- unity
- github-actions
refs:
- issue:GH-946
- pr:948
- run:20261211-224915-f5d0
confidence: 0.75
evidence: 1
created: 2026-12-11T22:58:22Z
updated: 2026-12-11T22:58:22Z
---

# CI : un job 'Tests Unity' SKIPPED n'est pas un échec

Dans la CI de PR, le job 'Tests Unity' est un wrapper SKIPPED : les vrais tests EditMode/PlayMode tournent sur le runner auto-hébergé Windows et remontent sous 'Tests Unity / Tests Unity' SUCCESS. Une revue qui lit le premier check conclurait à un échec ou à un test non lancé ; vérifier le second et le commentaire de test du runner.
