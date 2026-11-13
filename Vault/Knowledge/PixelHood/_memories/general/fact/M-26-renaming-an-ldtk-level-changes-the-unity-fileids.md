---
id: M-26
kind: fact
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:11Z
updated: 2026-11-09T22:21:11Z
---

# Renaming an LDtk level changes the Unity fileIDs of all its imported sub-objects; scene references must be remapped

LDtkUnity sub-objects (level GO, layers, tilemaps, colliders, entities) get fileIDs derived from their hierarchy path, so renaming a level (`ldtk rename-room`) changes thousands of fileIDs that `Level_1.unity` overrides/references. Done for PXH-122 on 2026-11-01: snapshot `path|type|index -> localFileId` of `Map1.ldtk` via Unity_RunCommand before and after reimport, then regex-replace `fileID: X, guid: eae0ee2f…` in the scene. Level_1 already carries ~22 180 dangling Map1 overrides; that number is the baseline, not a regression.

**Why:** skipping the remap silently breaks scene overrides a...
