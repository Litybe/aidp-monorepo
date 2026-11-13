---
id: M-24
kind: fact
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:08Z
updated: 2026-11-09T22:21:08Z
---

# Where the project's tickets live (GitHub issues on Litybe/PixelHood) and how branches/PRs reference them

Tickets are GitHub issues on the private repo `Litybe/PixelHood` (remote origin). Branches/PRs are named `Feature/PXH-<n>` / `[PXH-<n>]` where `<n>` is the GitHub issue number. Title prefixes act as labels: [CODE], [SPRITE], [ANIM], [JUMP], [MAP], [ENEMY]…

`gh` is not on PATH: call it as `& 'C:\Program Files\GitHub CLI\gh.exe'` in PowerShell (the `&` is required). Authenticated as Litybe since 2026-10-30.

Player prefab: `Assets/Prefab/Player/Player.prefab` = Animancer FSM (`PlayerController`), used by `Level_1.unity`. Legacy `Action/` + legacy prefabs deleted on 2026-10-31 (PR #94). See [...
