---
id: M-425
kind: convention
status: active
route: tooling
paths: []
tags:
- github
- pr
- permissions
refs:
- session:0a8dabb9-2f1d-4e70-915d-673b491d11cb
confidence: 0.7
evidence: 1
created: 2026-12-05T09:20:30Z
updated: 2026-12-07T21:46:12Z
---

# gh pr merge est bloqué par le classifieur de sécurité

Dans cette session, le classifieur de sécurité a bloqué `gh pr merge`. Ne pas contourner ce blocage : demander à l'utilisateur de merger lui-même la PR ou d'ajouter une règle de permission explicite pour cette commande, puis l'exécuter seulement après cette autorisation.

Lien avec la règle de merge (M-300, M-120) : le merge sans redemander reste la règle, mais si `gh pr merge` est bloqué, demander à l'utilisateur de merger au lieu de contourner.
