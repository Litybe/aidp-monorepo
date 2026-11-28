---
id: M-98
kind: decision
status: archived
route: doc
paths: []
tags:
- flow
- dev
- review
- boucle
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.7
evidence: 1
created: 2026-11-16T11:07:42Z
updated: 2026-11-25T16:13:20Z
---

# Le flow dev doit livrer une review avec les critères remplis

Les runs dev bouclent plusieurs fois sur la review parce que l'implémentation finit avec des critères non respectés. Vérifier les critères avant de passer en review, et qu'un seul fix ferme tous les findings d'une passe. Pourquoi : les boucles dev/review répétées viennent d'une faiblesse du flow, pas d'un problème ponctuel.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-125 (qualité avant vitesse).
