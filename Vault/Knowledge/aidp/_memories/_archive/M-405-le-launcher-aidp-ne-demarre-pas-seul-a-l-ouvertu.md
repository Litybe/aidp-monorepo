---
id: M-405
kind: gotcha
status: archived
route: tooling
paths:
- src/aidp-launcher/src/config.rs
tags:
- launcher
- daemon
- reboot
refs:
- session:a040079d-256e-40ed-ace1-bec864994e34
confidence: 0.9
evidence: 1
created: 2026-12-04T10:46:51Z
updated: 2026-12-06T18:10:46Z
---

# Le launcher AIDP ne démarre pas seul à l'ouverture de session

Après un redémarrage du PC, le launcher AIDP ne se relance pas automatiquement à l'ouverture de session. Il faut le relancer à la main pour que le daemon réponde de nouveau. Le runner pc-unity et le montage de W: reviennent seuls.
