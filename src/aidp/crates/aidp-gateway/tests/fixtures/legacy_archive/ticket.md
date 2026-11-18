---
aidp: ticket
key: GH-378
source: github
type: Bug
summary: 'fix(GH-282): test en échec'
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
created: 2026-11-10T09:36:33Z
updated: 2026-11-10T10:07:35Z
github:
  repo: Litybe/PixelHood
  number: 378
  url: https://github.com/Litybe/PixelHood/issues/378
  state: closed
  synced_at: 2026-11-10T10:07:31Z
  base_branch: feat/GH-282
  parent: 282
autopilot:
  attempts: 0
  queued_at: null
  started_at: 2026-11-10T09:53:07Z
  session_id: null
  run_id: null
  branch: fix/GH-378
  pr: null
  blocked_reason: null
  manual_priority: null
  flow: game-bug-code
  phase: dev
  phase_at: 2026-11-10T09:53:07.361478100Z
tags:
- aidp/ticket
- aidp/ticket/done
- service/PixelHood
- source/github
---
# GH-378 - fix(GH-282): test en échec

<!-- aidp:bug parent=282 base=feat/GH-282 -->
Bug remonté par l'échec du test de GH-282. Parente : #282.
Branche de base : `feat/GH-282` (la PR de ce bug vise cette branche, jamais `main`).

## Rapport d'échec

﻿---
aidp: artifact
stage: test
title: Test Unity GH-282 tour 3
tags: [aidp/artifact, aidp/test]
---

# Test Unity — GH-282 tour 3

## Test Unity — tour 3 : failed

**Compile gate (C1) : échec** — 2 erreurs, 0 warning. Le test s'arrête là : les suites EditMode/PlayMode et les scénarios n'ont pas tourné.

| Fichier | Ligne | Erreur |
|---|---|---|
| Assets/Scripts/Tests/Editor/HudRulesTests.cs | 126,29 | CS0103: The name 'HudLayout' does not exist in the current context |
| Assets/Scripts/Tests/Editor/HudRulesTests.cs | 132,29 | CS0103: The name 'HudLayout' does not exist in the current context |

Cause probable : `HudLayout` est dans le namespace `Ui.Hud.Models` (`Assets/Scripts/UI/Hud/Models/HudLayout.cs`) et le fichier de tests n'a que `using Ui; using Ui.Hud;`. Correctif : ajouter `using Ui.Hud.Models;`.

| Critère | Scénario | Résultat |
|---|---|---|
| CA-1..CA-5 | — | non exécutés (compile gate en échec) |

EditMode : non exécuté. PlayMode : non exécuté. Feel-check : aucun. Captures : aucune.
Résultat compile : C:\UNITY_PROJECT\PixelHood\.aidp\compile\results\t3-282-c1.json

## Critères d'acceptation

- CA-1 : le test qui a échoué sur #282 réussit après le correctif.
- CA-2 : aucun autre test de #282 ne régresse.

## Notes locales
