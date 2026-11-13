---
id: M-34
kind: fact
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:16Z
updated: 2026-11-09T22:21:16Z
---

# Ongoing adaptation of the aidp harness to personal Unity game dev (plan, repos on D:, decisions taken)

Adapting aidp (AI Dev Pipeline v7) from the user's work setup to personal Unity game dev (game: PixelHood, D:\CLAUDE_UNITY\mixandjam-celestemovement). Plan: D:\AIDP\src\aidp\docs\PLAN-GAMEDEV.md (copy in D:\CLAUDE_UNITY\aidp-perso-all\docs). Repos: D:\AIDP\src\aidp (Rust), D:\AIDP\src\aidp-e2e, D:\AIDP\skill; cleanup branch gamedev/p1-cleanup.

Decisions (2026-11-06):
- Remove Jira, Confluence, Sonar, CI autopilot/GHA, Teams, Mongo, SQS, KYC, deploy, Copilot review, Codex/Copilot providers, FFI/.NET.
- **Keep the knowledge graph** (kg / knowledge / graphify-context): the user runs graphify...
