---
id: M-228
kind: preference
status: archived
route: tooling
paths: []
tags:
- cargo
- verification
- preference
refs:
- session:dcc89219-2706-4f68-9849-056ed047567a
confidence: 0.9
evidence: 1
created: 2026-11-29T09:02:53Z
updated: 2026-12-06T18:10:46Z
---

# Une seule commande cargo à la fois

L'utilisateur demande de lancer une seule commande cargo à la fois pendant les vérifications locales. Ne pas enchaîner plusieurs builds ou tests cargo en parallèle. Raison : éviter les conflits de verrou et la surcharge machine pendant la revue de branche.
