---
type: note
domain: csharp
tags: [vcontainer, injection, entrypoint, itickable, factory]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.8
updated: 2026-11-11
source: skill:unity-csharp-dev
---

# VContainer : injection, entry points, création à l'exécution

## Injecter

**Classe C#** : injection par constructeur avec champs `readonly`. Plusieurs constructeurs : `[Inject]` sur celui à utiliser.

```csharp
public sealed class LeaderboardService : ILeaderboardService
{
    private readonly ILeaderboardRepository _repository;
    public LeaderboardService(ILeaderboardRepository repository) { _repository = repository; }
}
```

**MonoBehaviour** : injection par méthode `[Inject] public void Construct(IPlayerInput input)`. `[Inject]` seul n'injecte rien : l'objet doit être enregistré (`RegisterComponent*`), listé dans `Auto Inject Game Objects` du scope, ou créé par `IObjectResolver.Instantiate`.

Pas d'injection par champ ou propriété (`[Inject] private Foo _foo;`) : dépendance cachée, impossible à fournir en test.

## Entry points (logique sans MonoBehaviour)

| Interface | Appelé | Équivalent Unity |
|---|---|---|
| `IInitializable` | à la construction du scope | |
| `IStartable` | au premier frame | `Start` |
| `IAsyncStartable` | idem, async (`UniTask StartAsync(CancellationToken)`) | |
| `ITickable` | chaque frame | `Update` |
| `IFixedTickable` | chaque pas physique | `FixedUpdate` |
| `ILateTickable` | après `Update` | `LateUpdate` |
| `IDisposable` | à la destruction du scope | `OnDestroy` |

`RegisterEntryPoint<T>()` branche ces méthodes sur la PlayerLoop ; ajouter `.AsSelf()` si un autre type doit aussi recevoir `T`. Le token de `StartAsync` est annulé quand le scope est détruit. Les presenters et services de flux de jeu sont des entry points, pas des MonoBehaviour.

## Créer des objets à l'exécution

- Prefab à injecter : `_resolver.Instantiate(prefab, parent)`, jamais `Object.Instantiate` (les `[Inject]` ne seraient pas appelés).
- Objet créé autrement (Addressables, pool) : `_resolver.InjectGameObject(instance)`.
- Spawn fréquent : une factory enregistrée qui cache le conteneur au code métier :

```csharp
builder.RegisterFactory<Vector3, Enemy>(container =>
{
    return position => container.Instantiate(_enemyPrefab, position, Quaternion.identity, _enemyRoot);
}, Lifetime.Scoped);
public EnemySpawner(Func<Vector3, Enemy> createEnemy) { _createEnemy = createEnemy; }
```

- `IObjectResolver` ne s'injecte que dans une factory, un spawner ou un scope. Ailleurs c'est un service locator déguisé : demander la dépendance précise.

## Communication entre objets

Par défaut, un service expose un `event`, le presenter s'abonne et se désabonne dans `Dispose`. Pour beaucoup d'émetteurs et de récepteurs : MessagePipe (intégration VContainer `builder.RegisterMessagePipe()`) plutôt qu'un bus statique.

## Pièges

- Une `ITickable` qui alloue chaque frame : mêmes règles GC que `Update`.
- Un `Dispose` oublié : abonnement résiduel après la mort du scope.
- Dépendance cyclique entre deux services : extraire une interface commune ou un event.
- Résoudre une dépendance dans `Awake` d'un objet de scène : l'ordre n'est pas garanti ; utiliser `Construct` ou `Start`.
