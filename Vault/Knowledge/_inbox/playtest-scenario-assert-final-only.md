---
type: note
domain: tooling
tags: [playtest, scenario, unity]
agents: [executor, planner]
status: proposed
importance: 0.6
updated: 2026-11-24
source: run:20261124-194035-9cdc
action: add
scope: project
repo: PixelHood
candidate_of: "[[Knowledge/PixelHood/notes/tooling/playtest-runner-single-scene-unloads]]"
---
# Scénario Playtest : un seul assert, en fin de scénario

## Règle
Le format de scénario Playtest (com.aidp.playtest/Runtime/Services/ScenarioParser.cs) n'a qu'un bloc `assert` final. Les étapes acceptent hold/press/release/tap/wait/capture/cmd, pas d'assert.
## Pourquoi
Un CA qui demande une valeur à deux instants (ex. stonesVisible == false à 1,0 s puis true à 3,0 s) ne tient pas dans un scénario. Il se découpe en deux scénarios (ex. issue-597-ca4a et issue-597-ca4).
## Conséquence
Les CA à deux instants sont des fichiers de scénario supplémentaires, à prévoir dans le plan.

## Evidence
- 2026-11-24 run:20261124-194035-9cdc: GH-597 plan, spec_issue S-5 : T-4 et T-7 découpés en ca4a/ca4 et ca7a/ca7.
