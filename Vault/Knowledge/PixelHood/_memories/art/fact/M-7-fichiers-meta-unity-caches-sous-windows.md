---
id: M-7
kind: fact
status: active
route: art
paths: []
tags: []
refs:
- issue:GH-255
- run:20261109-142550-3a30
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:04Z
updated: 2026-11-10T07:34:23Z
---

# Fichiers .meta Unity cachés sous Windows

Sous Windows, les .meta générés par Unity portent l'attribut Hidden : il faut le retirer avant de les éditer puis le rétablir.
Why: Sans cela l'écriture des .meta échoue ou passe inaperçue lors de l'import d'un sprite (run 20261109-142550-3a30).
How: Avant d'éditer un .meta, retirer l'attribut Hidden (attrib -h) ; le restaurer après l'édition.
