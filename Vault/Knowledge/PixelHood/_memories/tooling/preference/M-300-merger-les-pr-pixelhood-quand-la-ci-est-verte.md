---
id: M-300
kind: preference
status: active
route: tooling
paths: []
tags:
- git
- pull-request
- ci
- merge
- PixelHood
refs:
- session:7ae3f0a8-9296-47c6-9567-e63ee4b0bcb8
confidence: 0.7
evidence: 1
created: 2026-12-01T20:33:59Z
updated: 2026-12-01T20:33:59Z
---

# Merger les PR AIDP et PixelHood quand la CI est verte

L'utilisateur a demandé de merger dès que tout est vert (CI et checks passés). Pour les PR du repo PixelHood, merger une fois la CI verte sans redemander. Ne pas étendre cette autorisation à d'autres repos ou à des PR dont la CI est rouge ou absente.

Règle unifiée (décision de l'utilisateur) : merger sans redemander, sur AIDP et PixelHood, dès que la CI et tous les checks sont verts. Jamais si la CI est rouge ou absente. Sur PixelHood l'auto-merge est désactivé : merge manuel après CI verte (M-289).
