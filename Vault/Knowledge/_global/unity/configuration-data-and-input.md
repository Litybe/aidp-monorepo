---
type: note
domain: unity
tags: [config, scriptableobject, streamingassets, input-system, ui]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.7
updated: 2026-11-11
source: skill:unity-csharp-dev
---

# Configuration (ScriptableObject, JSON), Input System, UI et build

## Où mettre une valeur réglable

Une valeur invariante (clé, tag, chemin, format) est une `const` ou `static readonly` dans `Models/XxxConstants.cs`. Une valeur réglable (vitesse, PV, délai, URL, taille) est dans un fichier de configuration, jamais une constante.

| Support | Quand | Lecture |
|---|---|---|
| ScriptableObject | tout réglage de gameplay édité dans l'éditeur | asset dans `_Project/Settings/`, classe dans `Scripts/Configs/`, injecté par `RegisterInstance` |
| JSON dans `StreamingAssets/` | conf modifiable sans rebuild ou fournie par un outil externe | lu par un repository |
| Remote config | réglage serveur | derrière un repository, avec la conf locale en repli |

Un ScriptableObject de conf ne se modifie pas à l'exécution (les changements persistent dans l'asset en éditeur) ; l'état runtime vit dans un service. Exceptions tolérées pour les nombres : `0` et `1` en arithmétique triviale, `0.5f` pour une moitié évidente, et les valeurs par défaut d'un champ de ScriptableObject (le fichier de conf est l'endroit de la valeur).

## Input System

Nouveau Input System : un asset InputActions avec des actions nommées. Jamais de `KeyCode` ou `Input.GetKey("space")` en dur. Le fichier C# généré depuis l'asset ne s'édite pas à la main : régénérer. Les entrées se bufferisent (input buffer) pour tolérer un appui légèrement trop tôt avant une action (voir game feel).

## UI

- TextMeshPro pour les textes ; texte affiché au joueur via localisation ou ScriptableObject de textes, jamais en dur.
- `Raycast Target` désactivé sur les éléments non cliquables.
- Un Canvas séparé pour les éléments qui changent souvent.
- Listeners ajoutés dans `OnEnable`, retirés dans `OnDisable`.

## Éditeur et build

Le code d'éditeur vit dans `Editor/` avec son asmdef, ou est entouré de `#if UNITY_EDITOR`. Pas de `Debug.Log` dans le code par frame en build. IL2CPP avec stripping élevé : `[Preserve]` ou `link.xml` pour les types créés par réflexion.

## Tests

Unity Test Framework : EditMode pour Services et Models (avec la DI, on les instancie avec des fakes d'interface, sans scène) ; PlayMode pour l'intégration (scope, prefabs, physique). Nom de test `Methode_Contexte_ResultatAttendu`, structure Arrange / Act / Assert. Chaque nouvelle fonctionnalité ajoute ses tests ; extraire la logique dans des helpers purs pour la rendre testable. Un test PlayMode charge la scène et vérifie qu'aucune `VContainerException` n'apparaît (câblage d'un scope).

## Vérification de compilation

Un `.sln` présent permet un premier signal avec `dotnet build`, mais la vraie validation est la console Unity : zéro erreur, zéro warning nouveau. Le gameplay se vérifie en plus en Play Mode.
