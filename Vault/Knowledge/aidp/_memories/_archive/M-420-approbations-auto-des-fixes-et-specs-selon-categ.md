---
id: M-420
kind: decision
status: archived
route: code
paths: []
tags:
- approval
- decision-engine
- flows
refs:
- session:5f723bdc-720d-429d-917d-c99815a061c2
confidence: 0.7
evidence: 1
created: 2026-12-04T18:42:56Z
updated: 2026-12-06T18:10:46Z
---

# Approbations auto des fixes et specs selon catégorie et gravité

Pour les approbations de spec et de fix, la décision se prend à partir d'une table catégorie × gravité, et non en demandant systématiquement à l'utilisateur. Les fixes peu graves peuvent être auto-approuvés ou auto-mergés. La table vit dans la politique d'approbation, pas dans les flows, qui restent agnostiques.
