---
type: note
domain: csharp
tags: [constants, magic-numbers, const, static-readonly, config]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer, executor, reviewer]
status: active
importance: 0.8
updated: 2026-11-24
source: skill:unity-csharp-dev
---

# Zéro magic number, zéro magic string : const, static readonly, configuration

## Trois endroits pour une valeur

Un littéral métier dans le code (`"Player"`, `5f`, `"https://..."`) est un défaut. Chaque valeur a une place :

| Nature de la valeur | Support | Exemple |
|---|---|---|
| primitive ou string connue à la compilation | `const` | `public const string PlayerTag = "Player";` |
| valeur calculée ou non primitive | `static readonly` | `public static readonly int SpeedHash = Animator.StringToHash("Speed");` |
| valeur qu'un designer peut vouloir régler | fichier de configuration (ScriptableObject, JSON) | vitesse, PV, délai, URL, taille |

Une valeur réglable n'est **pas** une constante : elle va dans la configuration.

## Organisation des constantes

Les constantes se groupent par domaine dans `Models/` : `TagConstants`, `LayerConstants`, `AnimatorParamConstants`, `ShaderPropConstants`, `SceneNameConstants`, `SaveKeyConstants`, `LeaderboardConstants` (fichiers `*Constants.cs`). Pas de `Constants.cs` géant. Elles se déclarent en tête de fichier. `nameof(...)` remplace un nom de membre écrit en string.

## Exceptions tolérées

`0` et `1` en arithmétique triviale (index, incrément), `0.5f` pour une moitié évidente, et les valeurs par défaut d'un champ de ScriptableObject (le fichier de configuration est l'endroit de la valeur).

## Tests inclus

Les tests suivent la même règle : pas de chaîne répétée, des constantes pour les noms de fichiers, d'entrées et de valeurs attendues. La règle s'étend aux shaders (propriété ou `#define` nommé) et aux scripts en général.

## Détection en revue

Rechercher dans le code métier : littéraux string de tags/layers/scènes/clés/chemins/URL, nombres de vitesse/dégâts/délais, `Animator.StringToHash("...")` inline plutôt que stocké en `static readonly`. En revue de PR, la gravité est mineure ou majeure selon l'impact (une URL en dur est majeure, un `0.5f` évident est toléré).

## Cas pratiques

- Tag/layer : `other.CompareTag(Tags.Player)`, `LayerMask.NameToLayer(Layers.Ground)` stocké en `static readonly int`.
- Paramètre d'Animator : classe `AnimatorParamConstants` avec hash en cache.
- Clé de sauvegarde : `SaveKeyConstants.PlayerHealth`.
- Propriété de shader : `ShaderPropConstants.BaseColor = Shader.PropertyToID("_BaseColor")`.
- Valeur de gameplay (saut, dash) : ScriptableObject `MovementSettings` exposé par interface, jamais une `const` modifiée à la main dans le code.

## Pourquoi

Une valeur réglable codée en dur oblige à recompiler pour équilibrer le jeu ; une string répétée fait échouer silencieusement un renommage ; un hash recalculé alloue ou coûte à chaque frame. Les constantes nommées documentent l'intention et se trouvent par recherche.
