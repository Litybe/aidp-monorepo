---
id: M-120
kind: preference
status: active
route: tooling
paths: []
tags:
- git
- pr
- merge
- workflow
refs:
- session:a9df54b8-1da6-45a1-84a6-d93d9206d708
confidence: 0.9
evidence: 1
created: 2026-11-16T17:36:50Z
updated: 2026-12-13T20:46:40Z
---

# Créer et merger la PR une fois les vérifications passées (AIDP)

Règle permanente sur aidp : vérifier, corriger si besoin, puis créer la PR et la merger sur main quand tout est vert, sans redemander ni étape de validation supplémentaire. Pourquoi : l'utilisateur l'a demandé explicitement (remplace « demander avant de créer la PR et de merger »). Limite : ne jamais merger si la CI est rouge. Pas de CI sur aidp-monorepo : tests locaux verts requis (M-216). Même règle que PixelHood M-300.
