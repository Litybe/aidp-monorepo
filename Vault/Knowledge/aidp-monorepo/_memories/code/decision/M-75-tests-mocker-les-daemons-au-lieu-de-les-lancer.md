---
id: M-75
kind: decision
status: active
route: code
paths: []
tags:
- tests
- daemon
- mocks
- performance
- daemons
refs:
- session:68f438ab-28d2-4737-b6d4-58dec41a3645
confidence: 0.9
evidence: 2
supersedes: M-74
created: 2026-11-13T12:58:18Z
updated: 2026-12-12T12:05:50Z
---

# Tests : mocker les daemons au lieu de les lancer

Ne pas lancer de daemons dans les tests : les remplacer par des mocks. Les démarrages et les attentes qui en découlent sont le principal problème de lenteur et de pics CPU. Les tests ne doivent pas non plus relire les fichiers source à l'exécution.
