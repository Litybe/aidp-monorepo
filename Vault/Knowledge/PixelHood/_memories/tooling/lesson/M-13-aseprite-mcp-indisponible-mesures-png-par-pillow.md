---
id: M-13
kind: lesson
status: active
route: tooling
paths: []
tags: []
refs:
- issue:GH-269
- run:20261109-155214-fbe4
confidence: 0.7
evidence: 1
created: 2026-11-09T20:05:05Z
updated: 2026-11-10T07:34:47Z
---

# Aseprite MCP indisponible : mesures PNG par Pillow, le reste reste reporté

Si le MCP Aseprite ne répond pas (CONNECT_TIMEOUT), la palette, l'alpha (0/255 seulement) et les pixels orphelins d'un PNG se mesurent avec Pillow via python -I. Les tags, le lint Aseprite, unity_validate et l'aperçu 1x ne se mesurent pas ainsi : les marquer « reporté » et non « ok ». Vérifié sur bust_aiguille (GH-269).
