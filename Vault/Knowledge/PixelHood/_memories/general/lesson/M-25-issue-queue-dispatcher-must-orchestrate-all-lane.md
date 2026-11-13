---
id: M-25
kind: lesson
status: active
paths: []
tags: []
refs: []
confidence: 0.7
evidence: 1
created: 2026-11-09T22:21:11Z
updated: 2026-11-09T22:21:11Z
---

# /issue-queue dispatcher must orchestrate all lanes alone; never wait for the user to report a finished child session

The /issue-queue dispatcher must run its whole pipeline → review → fix flow without the user stepping in. The user had to tell it once that a review had ended (2026-11-05) and objected: « Tu dois orchestrer sans mon intervention ».

**Why:** with parallel lanes, the app's side-sessions-event only fires once no child session is working, so a finished review or fix goes unseen while a pipeline is still running.

**How to apply:** every child prompt ends with an instruction to SendMessage its RESULT line to the dispatcher's session id. A cron heartbeat is useless: cron-triggered turns cannot s...
