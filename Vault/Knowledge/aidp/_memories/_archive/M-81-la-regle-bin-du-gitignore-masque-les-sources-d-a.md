---
id: M-81
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- gitignore
- aidp-testkit
refs:
- session:054ead7a-484d-4c09-9d17-277a5b4a222b
confidence: 0.7
evidence: 1
created: 2026-11-13T23:14:24Z
updated: 2026-11-19T17:21:47Z
---

# La règle bin/ du .gitignore masque les sources d'aidp-testkit

La règle `bin/` ignore aussi les dossiers bin contenant du code source. Les sources d'aidp-testkit/bin ont dû être re-trackées après un commit. Pour les dossiers bin de sources, préférer un motif ancré (/bin/) ou une exception explicite.
