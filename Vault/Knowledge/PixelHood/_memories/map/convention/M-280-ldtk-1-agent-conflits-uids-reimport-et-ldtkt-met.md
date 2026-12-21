---
id: M-280
kind: convention
status: active
route: map
paths:
- Map1.ldtk
- Map1.ldtk.meta
- Assets/MAP_LDTK/Map1.ldtk
- Assets/MAP_LDTK/Map1/B1_Lisiere.ldtkt.meta
tags:
- map-create
- worktree
- concurrence
- ldtk
- merge
- uid
- unity
- colliders
- reimport
- meta
- merge-conflict
refs:
- session:1102f5fa-9015-415a-9038-82bd86233210
- session:82a1337f-cec2-41a4-90cf-aaf918f03ff5
- session:53f7cd77-daf6-4ee9-88a4-c0f5c1dae2b2
confidence: 0.7
evidence: 5
supersedes: M-88
created: 2026-12-01T14:04:40Z
updated: 2026-12-20T13:46:29Z
---

# LDtk : 1 agent, conflits uids, réimport et .ldtkt.meta

Un seul agent édite Map1.ldtk à la fois, en worktree avec sauvegarde. Renommer une salle change les fileID Unity (remapper). Après merge, vérifier uids/nextUid. Réimporter Map1.ldtk avant Play Mode. Ne jamais committer le .ldtkt.meta re-sérialisé (~15k lignes).
