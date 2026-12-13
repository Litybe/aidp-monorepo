---
id: M-443
kind: preference
status: active
paths: []
tags: []
refs: []
confidence: 0.9
evidence: 1
created: 2026-12-12T12:09:27Z
updated: 2026-12-12T12:09:27Z
---

# Free LLM providers: always route every effort tier to the strongest models first

For the free providers (free, hermes-free via FreeLLM API), every tier (low/medium/high/fabulous) maps to auto:smart (chain sorted by intelligence), never auto:fast or auto:cheap: it costs nothing, so the strongest models come first. auto:fast put nvidia/nemotron-3.5-lightning on a unity-test prepare (GH-821) and it broke the stage.
