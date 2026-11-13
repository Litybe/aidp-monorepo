---
id: M-11
kind: lesson
status: active
route: art
paths: []
tags: []
refs:
- issue:GH-267
- run:20261109-140819-90ec
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-10T07:34:24Z
---

# Un PNG pixel art importé dans Unity arrive en filterMode Bilinear : vérifier Point à chaque import

Un sprite pixel art exporté puis importé dans Unity (cas bust_colin, PR #305) sort avec filterMode 1 (Bilinear), alors que la spec exige Point (0). Le réimport ne le corrige pas seul. **Why:** le flou de bord se voit en jeu sans erreur console. **How to apply:** après import d'un sprite pixel art, relire filterMode, ppu, mipmaps, compression et pivot dans le .meta ; corriger dans l'Inspector puis committer le .meta.
