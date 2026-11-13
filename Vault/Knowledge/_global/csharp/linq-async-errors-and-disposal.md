---
type: note
domain: csharp
tags: [linq, async, cancellation, exceptions, events, idisposable]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.75
updated: 2026-11-11
source: skill:unity-csharp-dev
---

# LINQ, async, gestion d'erreurs, events et IDisposable

## LINQ

LINQ sert à filtrer, projeter, trier, agréger : `Where`, `Select`, `OrderBy`, `Any`, `All`, `FirstOrDefault`, `ToDictionary`, `GroupBy`, `Sum`.

- `Any()` plutôt que `Count() > 0` ; `FirstOrDefault(predicate)` plutôt que `Where(...).FirstOrDefault()`.
- Matérialiser une seule fois (`ToList()`, `ToArray()`) un résultat parcouru plusieurs fois.
- **Interdit dans le code exécuté à chaque frame** (`Update`, `LateUpdate`, `FixedUpdate`, `ITickable.Tick`, callbacks physiques) : LINQ et les lambdas qui capturent allouent. Là, boucle `for` sur une liste en cache.
- OK dans l'initialisation, le chargement, les réactions à un event UI, les repositories, les services appelés ponctuellement.

## Async

UniTask si présent (`UniTask`, `UniTaskVoid`), sinon `Awaitable` (Unity 2023.1+), sinon `Task`.

- Toute méthode async prend un `CancellationToken` en dernier paramètre et le propage. Côté MonoBehaviour : `destroyCancellationToken` (Unity 2022.2+) ou `this.GetCancellationTokenOnDestroy()` (UniTask).
- Jamais `async void`. Fire-and-forget : `UniTaskVoid` ou `.Forget()` avec gestion d'erreur.
- Pas de `.Result` ni `.Wait()` : on bloque le main thread.
- Pas d'API Unity hors du main thread.

## Erreurs

- Les exceptions attendues (I/O, réseau, parsing) s'attrapent **à la frontière**, dans le repository, puis se traduisent en valeur par défaut, résultat d'échec ou log.
- Jamais de `catch (Exception) { }` vide : attraper le type précis.
- `ArgumentNullException` / `ArgumentOutOfRangeException` sur les entrées publiques invalides.
- Logs : un `ILogger` injecté ou `Debug.Log*` préfixé `[NomDuType]` ; les logs verbeux sortent du build via `[Conditional("UNITY_EDITOR")]` ou un define.
- Tout I/O externe (fichier, PlayerPrefs, HTTP, analytics) passe par un repository `IXxxRepository` ; un service n'utilise jamais `File`, `UnityWebRequest` ni `PlayerPrefs`.

## Events et ressources

- `event Action<T>` (ou `Action`) côté C# ; invocation `Changed?.Invoke(value)`.
- Toute souscription a sa désinscription symétrique : `OnEnable`/`OnDisable` pour un MonoBehaviour, constructeur ou `Start` / `Dispose` pour une classe C#.
- Une classe qui possède une ressource (`CancellationTokenSource`, abonnement, stream) implémente `IDisposable`. VContainer appelle `Dispose` sur les instances qu'il a créées quand le scope meurt.
- Communication découplée : events C# par défaut ; MessagePipe si beaucoup d'émetteurs et récepteurs ; éviter les bus statiques.

## Revue

Checklist : `CancellationToken` propagé, pas d'`async void`, pas de `.Result` ni `.Wait()`, pas de `catch` vide, chaque abonnement a son désabonnement, aucun LINQ par frame, erreurs I/O attrapées dans le repository avec un type précis.

## Cas fréquents

Un `foreach` avec LINQ dans `Update` pour trouver l'ennemi le plus proche : le remplacer par une boucle `for` qui garde la meilleure distance. Un `async` qui continue après la destruction de l'objet : lier l'annulation au `destroyCancellationToken`. Un `catch` générique qui avale une erreur de désérialisation : attraper `JsonException` dans le repository et renvoyer une valeur par défaut documentée.
