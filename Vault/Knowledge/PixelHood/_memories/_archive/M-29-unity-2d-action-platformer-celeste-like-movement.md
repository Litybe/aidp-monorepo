---
id: M-29
kind: fact
status: archived
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:13Z
updated: 2026-11-24T12:00:00Z
---

# Unity 2D action-platformer (Celeste-like movement + combat); player code is mid-migration from legacy Movement manage...

User (French-speaking) is building a 2D action-platformer in Unity (repo started from mixandjam "celestemovement"). Code lives in Assets/Scripts. As of 2026-10-30 the player exists in two parallel systems: legacy `Movement` + `*Manager` components (GroundManager) and the new Animancer FSM `PlayerController` + `PlayerStateBehaviour` states (GroundManagerV2). The user said they will explain the project progressively.

**Why:** knowing which system is "current" avoids editing dead code.
**How to apply:** ask/confirm which player system a change targets; prefer the FSM path (`AnimencerFMS/`) fo...

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-24.
