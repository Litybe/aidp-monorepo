---
aidp: ticket
key: GH-401
source: github
type: Bug
summary: 'fix(GH-284): test en échec'
status: done
priority: Medium
priority_rank: 3
service: PixelHood
template: null
track: bug
route: code
flow: game-bug-code
labels:
- bug
- bug:code
- aidp:done
components: []
epic: null
assignee: null
created: 2026-11-10T11:36:17Z
updated: 2026-11-10T12:01:55Z
github:
  repo: Litybe/PixelHood
  number: 401
  url: https://github.com/Litybe/PixelHood/issues/401
  state: closed
  synced_at: 2026-11-10T12:01:51Z
  base_branch: feat/GH-284
  parent: 284
autopilot:
  attempts: 0
  queued_at: null
  started_at: 2026-11-10T11:42:16Z
  session_id: null
  run_id: null
  branch: fix/GH-401
  pr: null
  blocked_reason: null
  manual_priority: null
  flow: game-bug-code
  phase: dev
  phase_at: 2026-11-10T11:42:16.136080500Z
tags:
- aidp/ticket
- aidp/ticket/done
- service/PixelHood
- source/github
---
# GH-401 - fix(GH-284): test en échec

<!-- aidp:bug parent=284 base=feat/GH-284 -->
Bug remonté par l'échec du test de GH-284. Parente : #284.
Branche de base : `feat/GH-284` (la PR de ce bug vise cette branche, jamais `main`).

## Rapport d'échec

﻿---
aidp: artifact
stage: test
title: Test Unity tour 2 (GH-284)
tags: [aidp/artifact, unity-test]
---
# Test Unity — tour 2 : failed

Commentaire PR : https://github.com/Litybe/PixelHood/pull/326#issuecomment-6766261309

- Compile gate : ok. EditMode 994/994, PlayMode 14/14.
- CA-1, CA-2, CA-4 : sonde manquante (fix = implémenter la sonde/commande). CA-1 et CA-2 restent couverts par MapRulesTests (EditMode).
- CA-3 : issue-284-ca3 en échec, sonde `map` sans sujet (la carte vit dans la pause, absente de PlaytestArena). Résultat : .aidp/playtest/results/issue-284-ca3-t3.json. Fix : commande `mapOpen`.
- Feel-check : aucun. Scénario commité : e6d497f.

## Critères d'acceptation

- CA-1 : le test qui a échoué sur #284 réussit après le correctif.
- CA-2 : aucun autre test de #284 ne régresse.

## Notes locales
