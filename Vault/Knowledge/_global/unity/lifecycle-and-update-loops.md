---
type: note
domain: unity
tags: [lifecycle, awake, update, fixedupdate, execution-order]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer, unity-playtester]
status: active
importance: 0.75
updated: 2026-11-24
source: skill:unity-csharp-dev
---

# Cycle de vie Unity et boucles Update / FixedUpdate / LateUpdate

## Qui fait quoi

| Méthode | Rôle |
|---|---|
| `Awake` | initialisation interne (cache de composants) |
| `OnEnable` / `OnDisable` | abonnements et désabonnements d'events |
| `Start` | ce qui dépend des autres objets |
| `Update` | input et logique par frame |
| `FixedUpdate` | physique (forces, `Rigidbody.MovePosition`) |
| `LateUpdate` | caméra, suivi |
| `OnDestroy` | libération des ressources |

Mouvement indépendant du framerate : `* Time.deltaTime` dans `Update`, `Time.fixedDeltaTime` en physique. Les inputs se lisent dans `Update`, les vélocités et forces s'appliquent dans `FixedUpdate`. Supprimer les callbacks Unity vides (`Update() {}`) : Unity les appelle quand même.

## Interaction avec l'injection

Avec VContainer, `[Inject] Construct` passe avant `Awake` pour un objet créé par `IObjectResolver.Instantiate`. Pour un objet déjà dans la scène, l'ordre dépend du Script Execution Order : utiliser la dépendance injectée dans `Construct` ou à partir de `Start`, jamais dans `Awake`. Pas de singleton statique de jeu forcé très tôt via `[DefaultExecutionOrder(-10000)]` : anti-pattern legacy, utiliser un service VContainer (cf. vcontainer-lifetime-scopes).

## Logique par frame hors MonoBehaviour

La logique par frame qui n'est pas de l'affichage va dans un `ITickable` VContainer (équivalent de `Update`), `IFixedTickable` ou `ILateTickable`, plutôt que dans un `Update` de MonoBehaviour. Les services restent du C# pur testable.

## Coroutines et async

- Mettre en cache `new WaitForSeconds(...)` dans un champ.
- Flux longs ou séquentiels : UniTask (ou `Awaitable`) avec `CancellationToken` plutôt que des coroutines imbriquées.
- Annulation liée à la vie de l'objet : `destroyCancellationToken` (Unity 2022.2+) ou `GetCancellationTokenOnDestroy()` (UniTask).
- Tweens (DOTween) : `Kill` ou lier le tween à l'objet (`SetLink(gameObject)`) pour éviter les tweens orphelins.

## Scènes

Les noms de scènes sont des constantes (`SceneNameConstants.Game`) ou des références de scène. Chargement async (`SceneManager.LoadSceneAsync` ou Addressables). Un test qui a besoin de plusieurs scènes les ouvre une par une et relève les données avant de fermer la scène : deux scènes ouvertes ensemble dupliquent leurs `Light2D` globales (erreur URP "More than one global light").

## Gameplay et physique

Une mise à jour d'état de joueur lue dans `Update` et appliquée dans `FixedUpdate` doit être bufferisée (input buffer) pour ne pas perdre un appui entre deux pas physiques. Le sol est détecté par raycast ou capteur dans `FixedUpdate`. Un appel `Rigidbody.velocity` dans `Update` crée du jitter ; `MovePosition` appartient à `FixedUpdate`.

## Pièges fréquents

- Abonnement à un event sans désabonnement symétrique (fuite, appels sur objet détruit).
- Dépendance lue dans `Awake` alors qu'elle est injectée plus tard.
- Logique de jeu dans `LateUpdate` (réservé à la caméra et au suivi).
- Utiliser `Time.time` pour un chrono de gameplay sensible à la pause : préférer un temps de jeu maîtrisé.
