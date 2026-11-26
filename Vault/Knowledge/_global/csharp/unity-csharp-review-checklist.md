---
type: note
domain: csharp
tags: [review, checklist, audit, severity]
agents: [unity-pr-reviewer, unity-review-fixer, unity-issue-implementer, reviewer]
status: active
importance: 0.85
updated: 2026-11-24
source: skill:unity-csharp-dev
---

# Checklist de revue Unity C# (grille de relecture et d'audit)

## Utilisation

Cette checklist sert à relire son propre code et de grille à un audit. Chaque constat d'audit porte : identifiant, gravité (bloquant, majeur, mineur, suggestion), catégorie, `fichier:ligne`, règle enfreinte, correctif. Un reviewer de PR classe ses commentaires par gravité ; un fixer corrige du plus grave au moins grave.

## Architecture

- Chaque type est dans le bon dossier (`Models`, `Configs`, `Repositories`, `Services`, `Presenters`, `Views`, `Scopes`).
- struct, enum, DTO et `*Constants.cs` sont dans `Models/`.
- Sens des dépendances respecté : pas de View vers Repository, pas de Service vers MonoBehaviour.
- Un type public par fichier ; le namespace suit le dossier.

## Magic values et configuration

- Aucun littéral string (tag, layer, scène, clé, chemin, URL, paramètre d'Animator) hors d'une classe de constantes.
- Aucun nombre métier en dur : il vient d'un ScriptableObject ou d'un JSON de configuration.
- `Animator.StringToHash` et `Shader.PropertyToID` en `static readonly`.
- Aucun ScriptableObject de configuration modifié au runtime.

## I/O et repositories

`System.IO`, `UnityWebRequest`, `PlayerPrefs`, SDK externes n'apparaissent que dans `Repositories/` ; chaque repository a son interface et est consommé par elle ; les erreurs I/O sont attrapées dans le repository avec un type précis.

## Injection de dépendances

Aucun singleton statique, `FindObjectOfType`, `GameObject.Find`, ni `Resolve` hors d'une factory. Dépendances en interfaces, injectées par constructeur (C#) ou `[Inject] Construct` (MonoBehaviour). Pas de `new` d'un service dans le code métier. Chaque type est enregistré dans un `LifetimeScope` ; un Singleton ne dépend pas d'un Scoped. Les prefabs à injecter passent par `IObjectResolver.Instantiate` ou une factory.

## C#

Nommage (PascalCase, `_camelCase`, `I...`, `...Async`), classes `sealed`, champs `readonly`, collections en `IReadOnly*`, LINQ hors boucle par frame, `CancellationToken` propagé, pas d'`async void`, pas de `.Result`/`.Wait()`, pas de `catch` vide, désabonnement symétrique, syntaxe compatible avec la version C# du projet (C# 9 par défaut).

## Unity

- `[SerializeField] private` plutôt que `public` ; `[Min]`, `[Range]`, `[Tooltip]` sur les champs de configuration.
- Composants en cache dans `Awake` ; aucun `GetComponent` ou `Find` dans `Update`.
- `CompareTag` plutôt que `tag ==` ; pas de `?.` ni `??` sur un `UnityEngine.Object`.
- Zéro allocation par frame ; API physiques `NonAlloc` ; pooling des objets créés souvent.
- Physique dans `FixedUpdate`, caméra dans `LateUpdate`, `Time.deltaTime` pour le mouvement.
- Pas de callback Unity vide ; les MonoBehaviour n'ont aucune règle métier (environ 150 lignes au plus).
- Code d'éditeur dans `Editor/` ou sous `#if UNITY_EDITOR`.

## Tests

Chaque service a des tests EditMode avec des fakes d'interface ; noms `Methode_Contexte_Resultat` ; Arrange / Act / Assert.

## Gravités typiques

Bloquant : erreur de compilation, `?.`/`??` sur objet Unity qui peut être détruit (majeur si l'objet ne peut pas l'être), fuite d'abonnement évidente, shader rose. Majeur : I/O hors repository, singleton statique, allocation par frame. Mineur : magic number évident, nommage. Suggestion : simplification de méthode longue.
