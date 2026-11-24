---
type: note
domain: csharp
tags: [feature, layers, presenter, repository, service, testing]
agents: [unity-issue-implementer, unity-review-fixer, planner]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:unity-csharp-dev
---

# Une feature de bout en bout : de Model à Scope (exemple leaderboard)

## Les couches dans l'ordre d'écriture

Une feature Unity traverse toutes les couches et s'écrit dans l'ordre Model, Config, Repository, Service, Presenter, View, Scope. L'exemple de référence est un leaderboard local (C# 9, VContainer, UniTask ; sans UniTask on remplace `UniTask` par `Awaitable` ou `Task`).

| Couche | Rôle dans l'exemple |
|---|---|
| Models | `LeaderboardConstants` (nom de fichier, format d'une ligne), `MenuPaths`, `ScoreEntry` (struct sérialisable immuable), `LeaderboardSaveData` (DTO de persistance : champ public toléré car c'est un format de fichier) |
| Configs | `ILeaderboardSettings` + `LeaderboardSettings : ScriptableObject` avec `[SerializeField, Min(1), Tooltip(...)] private int _maxEntries = 5;` ; asset dans `_Project/Settings/` ; `[CreateAssetMenu]` avec `nameof` et `MenuPaths` |
| Repositories | `ILeaderboardRepository` (LoadAsync/SaveAsync avec `CancellationToken`) et `FileLeaderboardRepository` : seul endroit avec `System.IO` ; attrape `IOException` à la frontière et renvoie une liste vide |
| Services | `LeaderboardService` (C# pur, `sealed`, dépendances injectées par constructeur) : event `Changed`, propriété `TopEntries`, `LoadAsync`, `SubmitAsync` ; LINQ OK car appelé sur event, pas par frame |
| Views | `ILeaderboardView` + `LeaderboardView : MonoBehaviour` : affiche (`Display`) et relaie l'input (`RefreshRequested`) ; listener ajouté dans `OnEnable`, retiré dans `OnDisable` |
| Presenters | `LeaderboardPresenter : IAsyncStartable, IDisposable` : s'abonne dans `StartAsync`, se désabonne et annule dans `Dispose` ; fire-and-forget par `.Forget()` |
| Scopes | Root scope (`RootLifetimeScope`) : `RegisterInstance<ILeaderboardSettings>` et `Register<ILeaderboardRepository, ...>(Lifetime.Singleton)` (repository et settings globaux), plus le service s'il est transverse. Scope de scène (`GameLifetimeScope`) : `RegisterComponent(view).As<ILeaderboardView>()` et `RegisterEntryPoint<LeaderboardPresenter>()` |

## Points d'attention de l'exemple

- Le service ne connaît ni la View ni `MonoBehaviour` ; le presenter fait la colle.
- Les valeurs réglables (`MaxEntries`) viennent de la configuration, le format de ligne d'une constante.
- Le presenter possède un `CancellationTokenSource` qu'il annule et libère dans `Dispose`.
- Les logs sont préfixés par `nameof(FileLeaderboardRepository)`.

## Test EditMode type

Un test de service instancie `new LeaderboardService(new InMemoryRepository(), new FakeSettings(MaxEntries))` avec des fakes d'interface, sans scène ni conteneur. Nom `SubmitAsync_MoreEntriesThanMax_KeepsBestScoresOnly` (`Methode_Contexte_ResultatAttendu`), constante `MaxEntries` plutôt que littéral, structure Arrange / Act / Assert. Avec UniTask, un `[UnityTest]` retourne `UniTask.ToCoroutine(async () => ...)`.

## Quand l'appliquer

Pour toute nouvelle fonctionnalité qui lit des données, affiche quelque chose et réagit à l'input. Les petites fonctionnalités purement locales peuvent omettre le Repository, mais jamais la séparation View / Service. Dans un projet existant avec des conventions différentes (singletons, FSM), étendre dans le style local et isoler la logique dans des helpers purs testables.
