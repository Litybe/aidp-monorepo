---
type: note
domain: unity
tags: [serialization, inspector, serializefield, references]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:unity-csharp-dev
---

# Sérialisation, Inspector et recherche d'objets

## Sérialisation

On préfère `[SerializeField] private` à un champ `public`, et on expose en lecture seule : `public float MoveSpeed => _moveSpeed;`. Auto-propriété sérialisée possible : `[field: SerializeField] public float MoveSpeed { get; private set; }`.

- Contraintes et aide dans l'Inspector : `[Min]`, `[Range]`, `[Tooltip]`, `[Header]` ; `OnValidate()` vérifie une conf incohérente.
- `[RequireComponent(typeof(Rigidbody))]` quand un composant en exige un autre.
- Références assignées dans l'Inspector ou injectées ; jamais de recherche par nom.
- `[FormerlySerializedAs("oldName")]` quand on renomme un champ sérialisé, sinon la valeur est perdue.
- `record` n'est pas sérialisé par Unity : utiliser `readonly struct` ou une classe `[Serializable]`.
- Ne pas renommer ni déplacer un MonoBehaviour sans son `.meta` (GUID) ; ne jamais supprimer les `.meta`.

## Recherche d'objets interdite

Interdits : `GameObject.Find`, `FindObjectOfType`, `FindObjectsByType`, `transform.Find("...")`, `SendMessage`, `Resources.Load("...")` avec chemin en dur.

- `GetComponent` uniquement dans `Awake`, résultat mis en cache dans un champ ; `TryGetComponent(out var x)` plutôt que `GetComponent` suivi d'un test null.
- Comparaison de tag : `other.CompareTag(Tags.Player)`, jamais `other.tag == "Player"` (allocation et magic string).
- Layers : `LayerMask` sérialisé, ou `static readonly int` issu de `LayerMask.NameToLayer(Layers.Ground)`.
- Assets chargés dynamiquement : Addressables ou référence sérialisée ; éviter `Resources/`.

## Hash d'Animator et de shader

Les paramètres d'Animator et de shader se référencent par hash mis en cache :

```csharp
public static class AnimatorParamConstants
{
    public static readonly int Speed = Animator.StringToHash("Speed");
}
_animator.SetFloat(AnimatorParamConstants.Speed, velocity);
```

Même chose avec `Shader.PropertyToID` pour `Material.SetFloat`. Ces classes de constantes vivent dans `Models/` (`TagConstants`, `LayerConstants`, `AnimatorParamConstants`, `ShaderPropConstants`, `SceneNameConstants`, `SaveKeyConstants`).

## Prefabs

Prefabs et prefab variants ; nested prefabs pour composer. Un objet de scène porteur de logique vient d'un prefab. Les objets créés à l'exécution et injectés passent par le conteneur (voir VContainer).

## Événements d'UI

Les listeners UI s'ajoutent dans `OnEnable` (`button.onClick.AddListener`) et se retirent dans `OnDisable`. On évite le câblage d'events dans l'Inspector pour la logique : il est invisible dans le code et fragile au renommage.

## Pièges

- Un champ privé non sérialisé n'apparaît pas dans l'Inspector ; un champ public se sérialise par accident.
- Renommer un champ sérialisé sans `FormerlySerializedAs` perd la donnée des prefabs et scènes.
- Les identifiants hérités d'un projet (orthographe fautive) se gardent : les renommer casse les références sérialisées.
