---
id: M-51
kind: decision
status: active
route: tooling
paths:
- src/aidp/crates/aidp-cli/src/commands/flow/unity_focus.rs
- skill/templates/unity-test.yaml
tags:
- unity
- playmode
- focus
- cli
refs:
- session:0b41a6f5-23e7-4484-bf5f-b593b540dc2d
confidence: 0.9
evidence: 1
created: 2026-11-12T15:27:25Z
updated: 2026-12-07T21:46:12Z
---

# Focus Unity par une commande CLI aidp, pas par un script PowerShell lancé par l'agent

Le focus de l'éditeur Unity avant chaque PlayMode passe par la commande `aidp flow unity-focus`. L'agent n'appelle que cette commande CLI et n'exécute pas de script PowerShell. Raison : demande explicite de l'utilisateur, et la logique reste versionnée et testée dans le binaire.

Les skills unity-test et map-test dépendent de cette commande : une version d'aidp antérieure lève `blocked: unity-editor`.
