---
type: note
domain: tooling
tags: [playtest, boss, arena-door, scenario]
agents: [unity-playtester, unity-issue-implementer]
status: active
importance: 0.6
updated: 2026-11-13
source: run:20261113-134712-9d30
---
# Scénario de reset d'arène : téléporter le joueur hors de DetectRange avant le respawn

## Règle
Dans un scénario PlaytestDriver qui fait `boss respawn` après un combat, téléporter le joueur hors de `DetectRange` (8) et de `LoseRange` (12) avant le respawn, avec la commande `teleport` (position absolue).
## Pourquoi
Si le joueur reste à proximité, le boss réapparu se ré-engage (`MiniBossAi.cs:154-159`) et `ArenaDoor.OnBossEngaged` referme l'Entrance avant l'assert. Le scénario échoue sans défaut produit.
## Vérifier
L'Entrance ouverte après `wait 300` prouve le reset, pas une perte de cible : `_engaged` ne retombe à `false` que dans `MiniBossAi.Hide()`.

## Evidence
- 2026-11-13 run:20261113-134712-9d30: GH-437 (PR #443), plan.md §3 et R-1 ; commit c0491c8e. Repro issue-437-repro rouge (door1.closed == true) sur issue-337-ca4.
