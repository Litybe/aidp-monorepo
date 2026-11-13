---
aidp: ticket
key: GH-389
source: github
type: Bug
summary: 'fix(GH-347): test en échec'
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
created: 2026-11-10T10:25:19Z
updated: 2026-11-10T10:48:56Z
github:
  repo: Litybe/PixelHood
  number: 389
  url: https://github.com/Litybe/PixelHood/issues/389
  state: closed
  synced_at: 2026-11-10T10:48:51Z
  base_branch: feat/GH-347
  parent: 347
autopilot:
  attempts: 0
  queued_at: null
  started_at: 2026-11-10T10:32:29Z
  session_id: null
  run_id: null
  branch: fix/GH-389
  pr: null
  blocked_reason: null
  manual_priority: null
  flow: game-bug-code
  phase: dev
  phase_at: 2026-11-10T10:32:29.087312100Z
tags:
- aidp/ticket
- aidp/ticket/done
- service/PixelHood
- source/github
---
# GH-389 - fix(GH-347): test en échec

<!-- aidp:bug parent=347 base=feat/GH-347 -->
Bug remonté par l'échec du test de GH-347. Parente : #347.
Branche de base : `feat/GH-347` (la PR de ce bug vise cette branche, jamais `main`).

## Rapport d'échec

﻿---
aidp: artifact
stage: test
title: Rapport de test Unity GH-347 tour 1
tags: [aidp/artifact, aidp/test]
---
# Test Unity — tour 1 : failed

- Compile gate : ok (0 erreur, 0 warning). Mémoire indisponible (consigné dans prepare).
- EditMode : 1036 tests, 1 échec : `Tests.Editor.MusicRulesTests.Play_SameTrack_DoesNothing` (`MusicRulesTests.cs:178`, IsTransitioning True au lieu de False ; reproductible sur 2 runs).
- PlayMode : 26/26.
- Scénarios CA-1..CA-10 : tous pass (résultats : `C:\UNITY_PROJECT\PixelHood\.aidp\playtest\results\issue-347-ca<k>.json`). Commit 53e65e5. CA-3 réassert après 4 000 ms; CA-3 et CA-6 n'isolent pas les instants intermédiaires (100 ms / 1 000 ms).
- Feel-check : aucun. Captures : aucune.
- Commentaire PR : https://github.com/Litybe/PixelHood/pull/373#issuecomment-6764915168

## Critères d'acceptation

- CA-1 : le test qui a échoué sur #347 réussit après le correctif.
- CA-2 : aucun autre test de #347 ne régresse.

## Notes locales
