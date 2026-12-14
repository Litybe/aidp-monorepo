---
id: M-8
kind: fact
status: active
route: tooling
paths: []
tags: []
refs:
- issue:GH-255
- run:20261109-142550-3a30
- issue:GH-254
- run:20261109-141937-56e4
confidence: 0.7
evidence: 2
supersedes: M-6
created: 2026-11-09T20:05:04Z
updated: 2026-12-13T20:46:43Z
---

# Scène active obsolète : EditorGuard et import PNG silencieux

Le log Editor contient des exceptions EditorGuard : la scène Assets/Tests/Playtest/Scenes/PlaytestArena.unity est introuvable (scène active périmée). Le compile gate reste ok. Ce n'est pas une erreur de compilation : vérifier si l'erreur cite une scène inexistante, ouvrir une scène valide, relancer. Le pont de compilation peut renvoyer ok sans importer les PNG : forcer l'import via Unity MCP ManageAsset Import, contrôler le compte rendu (sprite réellement importé), relire le .meta (PPU 100, Bilinear par défaut).
