---
type: note
domain: unity
tags: [unity, editor, idempotence]
agents: [executor, unity-pr-reviewer]
status: active
importance: 0.6
updated: 2026-11-24
source: run:20261124-194035-9cdc
---
# Menus de génération d'assets : mettre à jour en place, ne pas supprimer

## Règle
Un menu `Create*` qui génère des assets, des prefabs ou des scènes met à jour l'existant en place (GUID conservé) au lieu de supprimer puis recréer.
## Pourquoi
Supprimer un asset change son GUID : les références dans les scènes (ex. Level_1.unity, champ _sequence) et dans les prefabs cassent dès la deuxième exécution.
## Où
B1BeatsMenu.Save, BuildPrefab, GetOrAdd, GetOrAddChild (modèle CreateBeat01..03 et CreateBeat05).

## Evidence
- 2026-11-24 run:20261124-194035-9cdc: GH-597 plan, spec_issue S-2 : CreateBeat05 mis à jour en place, CA-9 vérifié par Beat05Tests.CreateBeat05_RunTwice_KeepsTwoAssetsAndSevenSteps.
