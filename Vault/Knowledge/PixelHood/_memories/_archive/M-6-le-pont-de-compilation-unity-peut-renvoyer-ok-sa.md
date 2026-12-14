---
id: M-6
kind: fact
status: superseded
route: tooling
paths: []
tags: []
refs:
- issue:GH-254
- run:20261109-141937-56e4
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:04Z
updated: 2026-12-13T20:46:43Z
---

# Le pont de compilation Unity peut renvoyer ok sans importer les PNG si EditorGuard échoue sur une scène absente.

Le pont compile renvoie ok mais n'importe pas le PNG : EditorGuard échoue en ouvrant Assets/Tests/Playtest/Scenes/PlaytestArena.unity (scène absente) avant le refresh. Contournement utilisé : forcer l'import via Unity MCP ManageAsset Import. Vérifier le compte rendu de l'import (sprite réellement importé) et ne pas se fier au seul ok de compilation. Why: l'import sans contrôle donnait des réglages par défaut (PPU 100, filtre bilinéaire). How to apply: sur un stage import Unity, relire les réglages du .meta après import.
