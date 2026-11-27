---
id: M-82
kind: gotcha
status: archived
route: tooling
paths:
- .gitignore
tags:
- gitignore
- bin
- aidp-testkit
refs:
- session:054ead7a-484d-4c09-9d17-277a5b4a222b
confidence: 0.7
evidence: 1
created: 2026-11-13T23:52:14Z
updated: 2026-11-25T16:13:20Z
---

# Le pattern bin/ du .gitignore masque les sources d'aidp-testkit

La règle bin/ du .gitignore ignore aussi les sources situées dans des dossiers bin/ (aidp-testkit). Ces fichiers ne sont pas suivis par git tant qu'on ne les force pas ou qu'on ne réécrit pas la règle. Vérifier git status après avoir ajouté des fichiers sous bin/ et restreindre la règle au build output.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-81.
