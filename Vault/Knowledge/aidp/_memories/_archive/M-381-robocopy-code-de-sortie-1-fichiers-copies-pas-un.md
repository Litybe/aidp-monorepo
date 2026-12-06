---
id: M-381
kind: gotcha
status: archived
route: tooling
paths: []
tags:
- robocopy
- windows
- powershell
refs:
- session:a040079d-256e-40ed-ace1-bec864994e34
confidence: 0.7
evidence: 1
created: 2026-12-03T17:34:00Z
updated: 2026-12-06T18:10:46Z
---

# robocopy code de sortie 1 = fichiers copiés, pas un échec

Sur Windows, robocopy renvoie 1 quand des fichiers ont été copiés avec succès. Ce n'est pas une erreur. Vérifier les échecs dans le résumé (colonne FAILED) plutôt que sur le code de retour seul.
