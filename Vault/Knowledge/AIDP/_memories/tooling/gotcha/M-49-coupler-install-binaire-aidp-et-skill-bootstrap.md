---
id: M-49
kind: gotcha
status: active
route: tooling
paths:
- skill/
tags:
- aidp
- skill_compat
- bootstrap
- flow-actions
- install
- unity-focus
- merge
refs:
- session:8b7c52f1-b16d-4237-bc0c-58ab8dcfeddc
- session:0b41a6f5-23e7-4484-bf5f-b593b540dc2d
confidence: 0.7
evidence: 2
supersedes: M-52
created: 2026-11-12T14:53:45Z
updated: 2026-12-20T13:46:28Z
---

# Coupler install binaire aidp et skill (bootstrap.ps1)

Installer binaire aidp et skill ensemble : après merge du skill ou ajout action gateway (ex. gh.pr_comment, unity-focus), relancer bootstrap.ps1. Le checkout local du skill ne met pas à jour le binaire installé.
