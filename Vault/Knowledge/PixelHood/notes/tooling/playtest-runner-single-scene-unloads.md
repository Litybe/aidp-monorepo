---
type: note
domain: tooling
tags: [playtest, scene, music]
agents: [unity-playtester, unity-issue-implementer]
status: active
importance: 0.6
updated: 2026-11-13
source: run:20261113-121049-1bfc
---
# Le runner Playtest déclenche sceneUnloaded entre deux scénarios

## Règle
Le PlaytestRunner charge chaque scénario en `LoadSceneMode.Single` : la scène précédente est déchargée et `SceneManager.sceneUnloaded` est émis entre deux scénarios. Tout état statique ou persistant (ex. capteur de musique sur `MusicManager`) doit donc se remettre à zéro à ce moment-là, sinon le scénario suivant hérite de l'état du précédent.
## Pourquoi
Le `MusicManager` persiste entre scènes (`DontDestroyOnLoad`) ; sans reset, Combat d'un scénario reste lisible au scénario suivant.
## Source
`D:/AIDP/src/aidp-unity/Packages/com.aidp.playtest/Runtime/Services/PlaytestRunner.cs:136-143` (lu, non exécuté).

## Evidence
- 2026-11-13 run:20261113-121049-1bfc: Plan GH-433, section Cause ; repro Combat_ThenNextScenario_StartsAmbient (commit beaf64c7). Non confirmé par exécution.
