---
type: note
domain: unity
tags: [gc, allocation, pooling, performance, physics]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.8
updated: 2026-11-11
source: skill:unity-csharp-dev
---

# Zéro allocation par frame, pooling et physique sans GC

## Règle

Dans le code exécuté à chaque frame (`Update`, `FixedUpdate`, `LateUpdate`, `ITickable.Tick`, callbacks physiques), aucune allocation : pas de `new List<>`, pas de LINQ, pas de concaténation de strings, pas de lambda qui capture une variable, pas de boxing. Le GC réveillé provoque des saccades ; sur un jeu 2D pixel art à 60 fps, un pic de GC est visible comme un hitch.

## Substitutions

| À éviter par frame | Remplacer par |
|---|---|
| LINQ (`Where`, `Select`...) | boucle `for` sur une liste mise en cache |
| `new List<T>()` | buffer `readonly` alloué une fois, `Clear()` |
| `string + string`, `$"..."` | `StringBuilder` en dehors, ou mise à jour seulement au changement |
| lambda qui capture | méthode nommée ou lambda `static` |
| `Physics.RaycastAll`, `OverlapSphere` | `RaycastNonAlloc`, `OverlapSphereNonAlloc` avec buffer |
| `GetComponent` | cache dans `Awake` |
| `tag ==` | `CompareTag` |
| `new WaitForSeconds` | instance en cache dans un champ |

LINQ reste bienvenu dans l'initialisation, le chargement, les réactions à un event UI, les repositories et les services appelés ponctuellement.

## Pooling

Pooler tout ce qui naît et meurt souvent : projectiles, ennemis, VFX, éléments d'UI. Utiliser `UnityEngine.Pool.ObjectPool<T>` (ou un pooler générique du projet). Un objet issu d'un pool et injecté passe par `IObjectResolver.InjectGameObject(instance)`.

## Transform et divers

- Mettre `transform` en cache si on y accède souvent dans une boucle.
- `SetPositionAndRotation` plutôt que deux affectations.
- Pas de `Debug.Log` dans le code par frame en build ; les logs verbeux passent par `[Conditional("UNITY_EDITOR")]` ou un define.
- UI : TextMeshPro, `Raycast Target` désactivé sur les éléments non cliquables, Canvas séparé pour les éléments qui changent souvent.

## Mesurer avant d'optimiser

Profiler (CPU, GC Alloc par frame), Memory Profiler, Frame Debugger. On cherche d'abord la colonne "GC Alloc" des frames de gameplay ; une allocation de plus de 0 B dans la boucle de jeu est un finding. Optimiser ce qui est mesuré, pas ce qu'on suppose.

## Revue

Checklist : zéro allocation par frame, API physiques `NonAlloc`, pooling des objets créés souvent, aucun `GetComponent` ou `Find` dans `Update`, aucun callback Unity vide.

## IL2CPP

Avec IL2CPP et un stripping élevé, un type créé seulement par réflexion reçoit `[Preserve]` ou une entrée dans `link.xml`. Avec plusieurs constructeurs, poser `[Inject]` sur celui que VContainer doit utiliser.
