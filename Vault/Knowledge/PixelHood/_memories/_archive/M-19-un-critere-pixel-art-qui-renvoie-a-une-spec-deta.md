---
id: M-19
kind: lesson
status: archived
paths: []
tags: []
refs:
- issue:GH-280
- run:20261109-152727-fe4c
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-09T20:20:27Z
---

# Un critère pixel art qui renvoie à une spec détaillée (CA-4) ne se vérifie pas sans cette spec dans le contexte du st...

Le stage test de GH-280 a rendu CA-4 en verdict minor parce que la spec détaillée n'était pas dans le contexte : seule une vérification visuelle a été faite. **Why:** sans l'extrait de spec, le verdict ne peut pas dire si chaque point est présent. **How to apply:** quand un critère renvoie à une spec, passer au stage test l'extrait de spec (chemin:Lx-Ly) avec les critères.
