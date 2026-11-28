---
id: M-28
kind: fact
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:12Z
updated: 2026-11-24T12:00:00Z
---

# Design decision D4 closed (jump range 11.4 retained over canon 23 cells) and where player/enemy numbers are pinned by tests

Since 2026-10-31 the player's air speed equals run speed (6 u/s, `_airSpeedFactor` 1), so jump range is 11.4 cells (13 with coyote 0.15 s) while canon §2.3 says 23. Recorded as decision D4 in `Docs/ROADMAP.md` §6; **decided by the user on 2026-11-24: 11.4 is retained as the reference jump range (current constants), not the canon 23**; `map-create/references/constants.md` and room-design rules were aligned to 11.4 on 2026-11-01. Phase 0 (RM-0.1→0.8) finished 2026-11-01: canon stats 100 HP/10 dmg, enemies HP = hits × 10, armor, combo ×1/×1/×1.5, telegraph `#ff7a1a`.

**Why:** maps drawn before 2026-10-31 assumed 23-cell gaps; gaps >13 cells are impossible without dash (re-check pre-2026-10-31 maps).
**How to apply:**...
