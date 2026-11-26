---
id: M-36
kind: lesson
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:16Z
updated: 2026-11-24T12:00:00Z
---

# Never install anything on C: (gaming disk); toolchains, binaries, data, caches go on D: (Unity work disk)

Install nothing on C:, with one assumed exception: the Unity projects live on `C:\UNITY_PROJECT\PixelHood` (lane test), `C:\UNITY_PROJECT\PixelHood_lane_dev` and `C:\UNITY_PROJECT\PixelHood_lane_bug`. Tools, toolchains, binaries, caches and data stay on D:. C: is the user's gaming disk; D: is the Unity work disk. If Rust/cargo is needed, install it on D: only (RUSTUP_HOME and CARGO_HOME under D:, e.g. D:\DevTools\rust).

**Why:** the user said so on 2026-11-06 while planning the aidp game-dev harness.

**How to apply:** binaries, toolchains, caches, npm/node_modules, the aidp gateway state (AIDP_GATEWAY_DIR) and vaults go on D:. aidp.exe already lives in D:\AIDP\bin and the vault in D:\AIDP\Vault. Prefer project-scoped `.claude/` (skills, commands) in the repo on D: over `~/.claude`; exception: the Claude dev agents live in `~/.claude/agents` (C:\Users\Litybe\.claude\agents), outside the repo. Ask before writing anything u...
