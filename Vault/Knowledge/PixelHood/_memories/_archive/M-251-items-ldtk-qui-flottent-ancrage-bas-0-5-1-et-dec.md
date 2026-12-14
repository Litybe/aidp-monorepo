---
id: M-251
kind: gotcha
status: superseded
route: map
paths: []
tags:
- ldtk
- pivot
- items
- ground
refs:
- session:4be5d652-04f6-4d7c-ba71-ddf567533d06
confidence: 0.7
evidence: 1
created: 2026-11-30T16:43:33Z
updated: 2026-12-13T20:46:46Z
---

# Items LDtk qui flottent : ancrage bas (0.5, 1) et décalage de 8 px

Les prefabs d'items importés depuis LDtk apparaissent au-dessus du sol alors que leur position est à 0. Piste retenue : ancrer les 10 entités items en bas (0.5, 1), puis décaler de 8 px chaque item placé pour garder la même boîte. Les Veillées posées directement dans la scène Level_1 ne passent pas par LDtk et doivent être vérifiées à part. Non vérifié en Play Mode à la fin de session.
