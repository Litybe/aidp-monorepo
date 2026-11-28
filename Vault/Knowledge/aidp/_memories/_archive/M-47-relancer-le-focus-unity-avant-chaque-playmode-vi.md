---
id: M-47
kind: preference
status: archived
route: tooling
paths:
- skill/templates/unity-test.yaml
- skill/templates/map-test.yaml
- src/aidp/crates/aidp-cli/src/commands/flow/unity_focus.rs
tags:
- unity
- playmode
- cli
- skill
refs:
- session:0b41a6f5-23e7-4484-bf5f-b593b540dc2d
confidence: 0.9
evidence: 1
created: 2026-11-12T14:32:33Z
updated: 2026-11-24T12:00:00Z
---

# Relancer le focus Unity avant chaque PlayMode via une commande CLI

L'utilisateur veut que la mise au premier plan de l'éditeur Unity avant chaque playmode soit gérée dans aidp (commande `flow unity-focus`) et non par un script PowerShell exécuté par l'agent. L'agent n'appelle que la commande CLI. Les skills unity-test et map-test dépendent de cette commande, donc une version d'aidp antérieure lève `blocked: unity-editor`.

Archivée le 2026-11-24 (audit des contradictions) : remplacée par M-51.
