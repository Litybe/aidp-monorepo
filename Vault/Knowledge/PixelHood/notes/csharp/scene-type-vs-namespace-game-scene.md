---
type: note
domain: csharp
tags: [csharp, namespace, compile-error]
agents: [unity-issue-implementer, unity-pr-reviewer]
status: active
importance: 0.6
updated: 2026-11-13
source: run:20261113-121049-1bfc
---
# UnityEngine.SceneManagement.Scene entre en conflit avec le namespace Game.Scene

## Règle
Dans un fichier du namespace `Game.*`, qualifier `UnityEngine.SceneManagement.Scene` (ex. paramètre de `OnSceneUnloaded`). Un `using` seul ne suffit pas.
## Pourquoi
Le namespace `Game.Scene` (dossier `Assets/Scripts/Game/Scene/`) masque le type `Scene` : erreur CS0118 à la compilation.
## Précédent
`MusicIntensitySensor.cs` (GH-433) : `OnSceneUnloaded(UnityEngine.SceneManagement.Scene scene)`.

## Evidence
- 2026-11-13 run:20261113-121049-1bfc: Déviation déclarée dans implement/implementation.json (GH-433) ; CS0118 constaté à la compilation batch.
