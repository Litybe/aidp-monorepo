---
id: M-441
kind: preference
status: archived
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-12-06T11:02:03Z
updated: 2026-12-13T20:46:46Z
---

# Free LLM providers: always route every effort tier to the strongest models first

For the free providers (free, hermes-free via FreeLLM API), every tier (low/medium/high/fabulous) maps to auto:smart (chain sorted by intelligence), never auto:fast or auto:cheap: it costs nothing, so the strongest models come first. auto:fast put nvidia/nemotron-3.5-lightning on a unity-test prepare (GH-821) and it broke the stage.
