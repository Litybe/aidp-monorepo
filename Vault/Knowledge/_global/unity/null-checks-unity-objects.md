---
type: note
domain: unity
tags: [null, destroyed-objects, operators, pitfall]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:unity-csharp-dev
---

# Null et objets Unity : pourquoi `?.` et `??` sont interdits sur UnityEngine.Object

## Le piège de l'opérateur ==

`UnityEngine.Object` surcharge l'opérateur `==`. Un objet détruit (GameObject, Component, ScriptableObject) vaut `null` avec `==` ou `!` mais **pas** avec `?.`, `??`, `is null` ou `ReferenceEquals`, car ces derniers contournent la surcharge. Un `_target?.DoSomething()` sur un objet détruit appelle donc la méthode sur un objet "mort" et lève une `MissingReferenceException`.

| Écriture | Sûre sur un type Unity ? |
|---|---|
| `if (_target == null)` | oui |
| `if (!_target)` | oui |
| `_target?.DoSomething()` | non |
| `_target ?? other` | non |
| `_target is null` | non |

Règle : sur un type Unity, utiliser `== null` ou `!obj`. Les opérateurs `?.` et `??` restent autorisés sur les types C# purs (services, DTO, `event Action`).

## Events C#

L'invocation d'un `event Action<T>` se fait avec `Changed?.Invoke(value)` : le délégué est un type C# pur, donc sûr. En revanche, une souscription non retirée sur un objet détruit appelle un handler sur un objet mort : toute souscription a sa désinscription (`OnEnable`/`OnDisable`).

## Autres conséquences

- `TryGetComponent(out var x)` renvoie un booléen : plus sûr qu'un `GetComponent` suivi d'un test null.
- Un champ `[SerializeField]` non assigné vaut `null` : vérifier dans `Awake` ou `OnValidate`.
- Un objet détruit en fin de frame reste "vivant" jusqu'à la fin de la frame : tester avant l'usage, pas après.
- Les `ScriptableObject` de configuration ne doivent pas être modifiés à l'exécution : en éditeur, les changements persistent dans l'asset. L'état runtime vit dans un service.

## Tests

En EditMode, un objet Unity détruit avec `Object.DestroyImmediate` se vérifie avec `Assert.IsTrue(obj == null)`, qui passe par la surcharge d'opérateur de Unity.

## Revue

Checklist : pas de `?.` ni `??` sur un `UnityEngine.Object`. En PR, un `?.`/`??` sur un `UnityEngine.Object` est BLOQUANT si l'objet peut être détruit, MAJEUR sinon, car il masque un bug latent. La correction est mécanique : `if (component != null) component.Do();` ou `if (!component) return;`.
