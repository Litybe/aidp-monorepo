---
id: M-31
kind: fact
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:15Z
updated: 2026-11-09T22:21:15Z
---

# How to run EditMode tests and check visuals through the Unity MCP bridge in this project

Via Unity MCP (`Unity_RunCommand`): as of 2026-11-01 `TestRunnerApi.Execute(new ExecutionSettings(filter){ runSynchronously = true })` with an ICallbacks logger works and runs the whole EditMode suite in one call (the "More than one global light" errors are harmless noise from additive scenes). `System.Reflection` is forbidden; call private/Animancer-typed methods via `System.Delegate.CreateDelegate` and read fields via `SerializedObject`. Types from the Animancer FSM assembly (e.g. `PlayerDashState`) can't be referenced directly in RunCommand: find components by `GetType().Name`.

New scri...
