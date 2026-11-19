---
id: M-92
kind: decision
status: archived
route: code
paths:
- src/aidp/crates/aidp-cli
tags:
- icone
- windows
- build.rs
- winresource
refs:
- session:690d315e-6674-42d1-a0d1-53a952c31784
confidence: 0.9
evidence: 1
created: 2026-11-15T16:11:43Z
updated: 2026-11-18T19:48:12Z
---

# Icône de aidp.exe = même logo que le launcher

L'icône du binaire aidp.exe (crate src/aidp/crates/aidp-cli) doit être le logo pixel-art Terminal bot. Même approche que le launcher : build.rs + winresource. Vérifier le build et extraire l'icône de l'exe avant de finaliser.
