---
type: note
domain: csharp
tags: [csharp9, naming, immutability, sealed, methods]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.75
updated: 2026-11-24
source: skill:unity-csharp-dev
---

# C# dans Unity : version du langage, nommage, types et méthodes

## Version du langage

Unity 6 et antérieur compile en **C# 9**. Lire `ProjectSettings/ProjectVersion.txt` et `Assets/csc.rsp` avant d'écrire.

- Autorisés : `switch` expression, pattern matching (`is not null` : types C# purs seulement, jamais sur un `UnityEngine.Object`, cf. null-checks-unity-objects ; `and`/`or`), `new()` target-typed, `using var`, static local functions, `init` (avec un shim `IsExternalInit`).
- Interdits tant que `csc.rsp` ne monte pas la version : namespace file-scoped, primary constructor, collection expression `[]`, `required`, raw string literals.
- `record` : à éviter, Unity ne le sérialise pas ; préférer `readonly struct` ou une classe `[Serializable]`.

## Nommage

| Élément | Convention | Exemple |
|---|---|---|
| type, méthode, propriété, event, const | PascalCase | `ScoreService`, `MaxEntries` |
| interface | `I` + PascalCase | `IScoreRepository` |
| champ privé (sérialisé ou non) | `_camelCase` | `_moveSpeed` |
| paramètre, variable locale | camelCase | `playerName` |
| méthode async | suffixe `Async` | `LoadAsync` |
| enum | singulier ; pluriel si `[Flags]` | `EnemyType`, `DamageFlags` |
| handler d'event | `On` + event | `OnRefreshRequested` |

Pas d'abréviation (`btn`, `mgr`, `tmp`), pas de notation hongroise, pas de suffixe `Manager` fourre-tout : nommer la responsabilité (`ScoreService`, `EnemySpawner`). Quand un projet existant a une orthographe fautive d'identifiants, on la garde (renommer casse les références sérialisées). Une convention de forme déjà en place dans le projet gagne sur les préférences locales.

## Types et immutabilité

- `sealed` par défaut ; on ouvre à l'héritage quand on en a besoin ; composition plutôt qu'héritage.
- Champs `readonly` dès que possible ; `readonly struct` pour un petit type valeur (environ 16 octets au plus, immuable).
- Exposer `IReadOnlyList<T>` / `IReadOnlyDictionary<TKey, TValue>`, jamais une `List<T>` mutable interne.
- Visibilité minimale : `private` par défaut, `internal` pour le partage intra-assembly.
- Un `enum` plutôt que plusieurs `bool` ou un `int` d'état ; `switch` expression avec branche `_ => throw new ArgumentOutOfRangeException(...)`.

## Méthodes

Une responsabilité ; environ 30 lignes au plus ; 3-4 paramètres au plus (au-delà, un struct de paramètres). Guard clauses et retour anticipé plutôt que des `if` imbriqués. Expression-bodied member pour les one-liners. `var` quand le type se lit à droite du `=`. Pas de `#region`. Un commentaire explique le pourquoi, jamais le quoi ; XML doc (`///`) sur les interfaces publiques.

## Chaînes

Interpolation `$"..."` ; `StringBuilder` dans une boucle. Comparaison : `string.Equals(a, b, StringComparison.Ordinal)` (ou `OrdinalIgnoreCase`). Texte affiché au joueur : localisation ou ScriptableObject de textes.

## SOLID, version courte

S : une classe a une raison de changer. O : on étend par une nouvelle implémentation d'interface, pas par un `if (type == ...)`. L : une implémentation respecte le contrat de son interface. I : petites interfaces ciblées (`IScoreReader` / `IScoreWriter`). D : on dépend d'abstractions injectées.
