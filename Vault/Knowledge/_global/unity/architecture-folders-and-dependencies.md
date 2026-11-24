---
type: note
domain: unity
tags: [architecture, folders, layers, asmdef, namespaces]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer, planner]
status: active
importance: 0.85
updated: 2026-11-24
source: skill:unity-csharp-dev
---

# Architecture Unity : arborescence, couches et sens des dépendances

## Arborescence cible

Le code du jeu vit sous `Assets/_Project/` (le "_" le garde en tête, séparé des plugins). Chaque type de classe a un dossier précis sous `Scripts/` :

| Je crée... | Dossier | Exemple |
|---|---|---|
| struct, enum, DTO, valeur métier | `Models/` | `ScoreEntry`, `EnemyType` |
| constantes (clés, tags, chemins, formats) | `Models/` | `LeaderboardConstants`, `TagConstants` |
| ScriptableObject de réglages + interface | `Configs/` | `LeaderboardSettings` |
| accès fichier / API / PlayerPrefs / event externe | `Repositories/` | `FileLeaderboardRepository` |
| règle métier, calcul, état de jeu | `Services/` | `LeaderboardService` |
| colle service-view, flux de jeu | `Presenters/` | `LeaderboardPresenter` |
| composant qui affiche ou capte l'input | `Views/` | `LeaderboardView` |
| LifetimeScope ou IInstaller | `Scopes/` | `GameLifetimeScope` |
| extension, helper sans état | `Utils/` | `TransformExtensions` |
| outil d'éditeur, inspector custom | `Editor/` | `LeaderboardSettingsEditor` |

Autour : `Tests/EditMode`, `Tests/PlayMode`, `Settings/` (assets ScriptableObject), `Prefabs/`, `Scenes/`, `Art/`, `Audio/`, `UI/`, et `StreamingAssets/` pour les JSON de conf. Un projet qui grossit crée un sous-dossier par feature dans chaque couche (`Services/Leaderboard/`, `Views/Leaderboard/`) : on garde le découpage par couche.

## Sens des dépendances

Views envoient des events aux Presenters, qui appellent des Services, qui appellent des Repositories, qui manipulent des Models. Les Configs sont lues par tous. Seul le Scope connaît les types concrets pour câbler l'injection.

- Models ne dépendent de rien (hors `UnityEngine` pour `Vector3` ou `[SerializeField]`).
- Un Service ne connaît ni View ni MonoBehaviour ; il expose des events ou des valeurs, le Presenter les pousse vers la View.
- Une View ne référence jamais un Repository ; un Repository ne référence jamais un Service.
- Les couches se parlent par interfaces (`ILeaderboardService`, `ILeaderboardView`).
- L'interface se range à côté de son implémentation.

## Fichiers et namespaces

Un type public par fichier, nom du fichier égal au nom du type (exigé par Unity pour MonoBehaviour et ScriptableObject). Le namespace suit le dossier (`MyGame.Models`, `MyGame.Services.Leaderboard`). Jamais de code dans le namespace global.

## Assembly definitions

Au minimum `MyGame.Runtime`, `MyGame.Editor` (plateforme Editor uniquement) et un asmdef par dossier de tests : compilation plus rapide et éditeur hors build. Option : un asmdef `MyGame.Domain` pour Models + Services avec **No Engine References** : le compilateur garantit une logique métier sans Unity (Models sans `UnityEngine`, settings lus via interface). Les références d'asmdef suivent le sens des dépendances, sans cycle.

## Règle des red flags

Arrêter et corriger si l'on voit : champ `public` sérialisé, `GetComponent` ou `Find` dans `Update`, `new` d'un service à la main, littéral `"Player"` ou `5f` dans du code métier, `using System.IO` ou `UnityEngine.Networking` hors de `Repositories/`, MonoBehaviour qui porte des règles métier ou dépasse environ 150 lignes.

## Workflow d'écriture

Écrire dans l'ordre Model, Config, Repository, Service, Presenter, View, Scope. Enregistrer chaque type dans le bon LifetimeScope (root pour ce qui vit tout le jeu, scène pour le reste). Relire avec la checklist de revue, vérifier la console (zéro erreur, zéro warning nouveau) et ajouter des tests EditMode pour chaque service.
