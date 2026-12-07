---
id: M-232
kind: gotcha
status: active
route: code
paths:
- Assets/Scripts/Playtest/**
tags:
- playtest
- reset
refs:
- issue:GH-688
- pr:799
- run:20261129-175041-d204
confidence: 0.8
evidence: 1
created: 2026-11-29T18:01:08Z
updated: 2026-12-06T20:41:34Z
---

# Un singleton DontDestroyOnLoad garde son état entre deux scénarios playtest joués en lot

MusicManager survit aux scénarios : Play de la piste déjà en cours est sans effet et LoopWraps fuit (scénario vert seul, rouge en lot). Tout nouvel état persistant lu par une sonde doit être remis à zéro dans resetGameState, avec un test EditMode.
