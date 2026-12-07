---
id: M-124
kind: decision
status: active
route: code
paths:
- D:\AIDP\skill\scripts\unity_tests.py
tags:
- unity
- tests
- playmode
- batchmode
refs:
- session:d02d894d-16ae-4695-8355-aae7b052a9d2
confidence: 0.9
evidence: 6
created: 2026-11-16T18:01:36Z
updated: 2026-11-24T12:00:00Z
---

# Tests Unity : mode par lane (test = Editor ouvert + pont fichier, dev/bug = batchmode)

Le mode d'exécution des tests Unity dépend de la lane :
- **Lane TEST** (C:\UNITY_PROJECT\PixelHood) : Editor ouvert + pont fichier. Le batchmode y est impossible car l'Editor garde le projet ouvert (cf. M-111).
- **Lanes DEV et BUG** (C:\UNITY_PROJECT\PixelHood_lane_dev et PixelHood_lane_bug) : batchmode par défaut ; PlayMode seulement si le test en a vraiment besoin (éditeur requis). Remplacer par des tests sans Editor (EditMode ou batchmode, y compris PlayMode exécuté en batchmode) tout ce qui le permet.

Dans tous les cas, les tests sont lancés par script et leurs résultats renvoyés à l'agent, qui ne les exécute pas lui-même (cf. M-105).

Pourquoi : le PlayMode est plus lent et exige l'Editor, donc il sérialise les runs ; le batchmode est plus simple à exécuter sans perte de qualité. AiBridge fonctionne ainsi : s'il n'utilise pas PlayMode pour un cas, il y a probablement une raison à vérifier avant de l'ajouter.
