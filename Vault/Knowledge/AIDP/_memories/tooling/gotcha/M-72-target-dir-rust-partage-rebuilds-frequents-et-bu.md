---
id: M-72
kind: gotcha
status: active
route: tooling
paths: []
tags:
- rust
- cargo
- build-performance
refs:
- session:68f438ab-28d2-4737-b6d4-58dec41a3645
confidence: 0.7
evidence: 1
created: 2026-11-12T21:01:24Z
updated: 2026-12-07T21:46:12Z
---

# Target dir Rust partagé : rebuilds fréquents et builds à froid très longs

Sur AIDP, le target dir partagé provoque des rebuilds fréquents (build à froid mesuré à 17 min) et environ 30 s de rustc par test it_gh_*. Constat de session, non vérifié après correction : à revérifier avant d'en tirer une conclusion sur le cache.
