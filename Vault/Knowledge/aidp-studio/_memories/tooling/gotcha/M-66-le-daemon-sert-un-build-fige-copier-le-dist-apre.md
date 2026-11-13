---
id: M-66
kind: gotcha
status: active
route: tooling
paths:
- D:\AIDP\src\aidp-studio\dist
tags:
- daemon
- build
- deploiement-local
refs:
- session:d53281fa-f49b-4eab-b9e2-80883e67b748
confidence: 0.7
evidence: 1
created: 2026-11-12T19:02:12Z
updated: 2026-11-12T19:02:12Z
---

# Le daemon sert un build figé : copier le dist après chaque build du studio

Le daemon sert le dossier D:\AIDP\src\aidp-studio\dist. Un build fait dans un autre dossier (ex. aidp-studio-cache\dist) n'apparaît pas dans le studio tant qu'il n'est pas copié dans le dossier servi.
