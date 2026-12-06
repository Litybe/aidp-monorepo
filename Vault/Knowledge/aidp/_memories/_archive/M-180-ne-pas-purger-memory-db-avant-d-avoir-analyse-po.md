---
id: M-180
kind: preference
status: archived
route: tooling
paths:
- gateway/memory/memory.db
tags:
- memory
- process
refs:
- session:9726a004-7004-426e-a6e4-de3474d55bdf
confidence: 0.9
evidence: 1
created: 2026-11-19T19:52:55Z
updated: 2026-12-06T18:10:46Z
---

# Ne pas purger memory.db avant d'avoir analyse pourquoi elle est si grosse

L'utilisateur demande de ne pas supprimer ni purger memory.db tant que la cause de sa taille n'est pas comprise. Commencer par une analyse en lecture seule (chunks par dossier, nombre de vecteurs), puis corriger la conception.
