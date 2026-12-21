---
id: M-105
kind: decision
status: active
route: code
paths:
- skill/templates/unity-test.yaml
- skill/templates/recipes/unity-verify.md
- skill/templates/flows/README.md
- skill/scripts/unity_tests.py
- D:\AIDP\skill\scripts\unity_tests.py
- src/aidp/crates/aidp-cli/src/commands/flow/unity_focus.rs
- C:\UNITY_PROJECT\PixelHood
tags:
- unity
- tests
- flows
- pipeline
- playmode
- batchmode
- focus
- cli
- lockfile
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
- session:0b41a6f5-23e7-4484-bf5f-b593b540dc2d
confidence: 0.9
evidence: 5
supersedes: M-116
created: 2026-11-16T15:20:25Z
updated: 2026-12-20T13:46:29Z
---

# Tests Unity : script batchmode et aidp flow unity-focus

Lancer les tests Unity via script en batchmode par défaut (PlayMode seulement si nécessaire). Avant PlayMode, appeler aidp flow unity-focus (pas de script PowerShell ad hoc). Batchmode échoue si Editor ouvert sur le même projet (UnityLockfile).
