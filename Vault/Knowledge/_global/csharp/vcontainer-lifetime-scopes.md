---
type: note
domain: csharp
tags: [vcontainer, lifetimescope, lifetime, di, registration]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.85
updated: 2026-11-24
source: skill:unity-csharp-dev
---

# VContainer : LifetimeScope, durées de vie et enregistrement

## Scopes

VContainer (package `jp.hadashikick.vcontainer`) organise l'injection de dépendances autour de `LifetimeScope`.

- **Root scope** (projet) : un prefab `RootLifetimeScope` déclaré dans `VContainerSettings` (Create > VContainer > VContainer Settings). Il porte ce qui vit tout le jeu : repositories, settings globaux, services transverses (audio, sauvegarde).
- **Scope de scène** : un `LifetimeScope` par scène (`GameLifetimeScope`, `MenuLifetimeScope`), enfant du root (champ `Parent` de l'Inspector). Il porte views, presenters et services propres à la scène.
- **Scope enfant à la volée** (niveau, popup) : `currentScope.CreateChild(builder => ...)` ou `CreateChildFromPrefab(...)`. Appeler `Dispose()` sur ce scope en sortie, sinon fuite.
- Un scope qui grossit regroupe ses enregistrements par feature dans un `IInstaller` (`LeaderboardInstaller : IInstaller`) appelé par `installer.Install(builder)` dans `Configure`.
- Un `LifetimeScope` ne contient que du câblage, jamais de logique.

## Enregistrer

```csharp
// RootLifetimeScope : repositories, settings globaux, services transverses
protected override void Configure(IContainerBuilder builder)
{
    builder.RegisterInstance<ILeaderboardSettings>(_leaderboardSettings);
    builder.Register<ILeaderboardRepository, FileLeaderboardRepository>(Lifetime.Singleton);
    builder.Register<LeaderboardService>(Lifetime.Singleton).As<ILeaderboardService, ILeaderboardReader>();
}

// GameLifetimeScope (scène) : views, presenters, entry points propres à la scène
protected override void Configure(IContainerBuilder builder)
{
    builder.RegisterComponent(_leaderboardView).As<ILeaderboardView>();
    builder.RegisterComponentInHierarchy<HudView>().As<IHudView>();
    builder.RegisterEntryPoint<LeaderboardPresenter>();
}
```

- Configuration : ScriptableObject sérialisé sur le scope, exposé par interface via `RegisterInstance`.
- C# pur : toujours par interface (`Register<IFoo, Foo>`).
- MonoBehaviour de scène : `RegisterComponent(_view)` (référence sérialisée, préféré) ou `RegisterComponentInHierarchy<T>()` (recherche à l'initialisation seulement).
- Entry points : `RegisterEntryPoint<T>()` remplace les MonoBehaviour "Manager".

## Lifetime

| Lifetime | Usage |
|---|---|
| `Singleton` | une instance par conteneur racine (repositories, services globaux) |
| `Scoped` | une instance par `LifetimeScope` (services d'une scène ou d'un niveau) |
| `Transient` | une nouvelle instance à chaque résolution (objets légers sans état) |

**Règle de cohérence** : un `Singleton` ne dépend jamais d'un `Scoped`, sinon il garde une instance morte avec la scène.

## Anti-patterns

- `static Instance` / singleton MonoBehaviour : remplacer par `Lifetime.Singleton` dans le root scope.
- `container.Resolve<T>()` au milieu du code métier : injection par constructeur.
- Enregistrer un type concret et le consommer en concret : utiliser `.As<IInterface>()` et consommer l'interface.
- Un `LifetimeScope` qui contient de la logique.

## Tests

Un service se teste en EditMode avec des fakes : `new LeaderboardService(new FakeLeaderboardRepository(), new FakeLeaderboardSettings())`, sans conteneur. Le câblage d'un scope se vérifie par un test PlayMode qui charge la scène et s'assure qu'aucune `VContainerException` n'apparaît.

## Checklist de revue

Chaque type est enregistré dans un `LifetimeScope` ; un Singleton ne dépend pas d'un Scoped ; aucune dépendance concrète consommée directement ; aucun `new` d'un service ou d'un repository dans le code métier.
