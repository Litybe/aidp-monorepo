---
id: M-188
kind: gotcha
status: archived
route: tooling
paths:
- src/aidp/docs/memory.md
tags:
- memory
- daemon
- search
refs:
- session:a8a8a27d-1315-4323-bb07-128e6dd1c330
confidence: 0.7
evidence: 1
created: 2026-11-20T09:03:35Z
updated: 2026-12-06T18:10:46Z
---

# Avertissement embedding indisponible = daemon arrêté

Quand le daemon mémoire est arrêté, la recherche n'utilise que les mots-clés et affiche « embedding model unavailable ». Ce n'est pas une panne : relancer le daemon réutilise les vecteurs existants et redonne la recherche hybride.
