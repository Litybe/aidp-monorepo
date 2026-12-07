---
id: M-33
kind: lesson
status: superseded
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:16Z
updated: 2026-11-24T12:00:00Z
---

# Which Claude model each aidp pipeline stage may use: Opus only for planning and chosen graphic stages

In aidp pipeline templates (D:\AIDP\skill\templates\*.yaml), Opus is reserved for planning stages and graphic creation stages. Every other stage runs on Sonnet (implement, review, verify, doc write, knowledge). Mechanical git/prepare stages (prepare, report, verdict, pr, ready) run on Haiku.

`art-produce` has an explicit allocation from the user: brief sonnet, generate_pixellab sonnet (Pixellab from the reference attached to the ticket, generated with Pixellab), animate opus, fix sonnet. The generate_reference stage was removed (M-193).

`flow-doctor` also has an explicit allocation (2026-11-09): prepare haiku, diagnose...
