# Exemple complet — route `dev`

Titre : `feat(player): ajouter le double saut`
Labels : `enhancement`, `dev`, `aidp:ready`

Numéro d'issue supposé : 42.

~~~markdown
## Contexte
Le personnage ne saute qu'une fois (`PlayerMovementService.TryJump`). Le game design
(`Docs/GameDesign/03_Movement.md`, section « Saut ») prévoit un saut supplémentaire en l'air pour
franchir les plateformes du monde 2. Aucune issue liée.

## Objectif
Le joueur peut sauter une seconde fois en l'air, une fois par séquence de saut, avec une hauteur
réglable.

## Description technique

### Fichiers
| Fichier | Statut | Rôle |
|---|---|---|
| `Assets/_Project/Scripts/Configs/JumpConfig.cs` | nouveau | ScriptableObject des réglages de saut |
| `Assets/_Project/Scripts/Models/JumpState.cs` | nouveau | struct de l'état de saut (sauts restants, au sol) |
| `Assets/_Project/Scripts/Services/PlayerMovementService.cs` | modifié | gère les sauts supplémentaires |
| `Assets/_Project/Scripts/Scopes/GameplayLifetimeScope.cs` | modifié | enregistre `JumpConfig` |
| `Assets/_Project/Tests/EditMode/PlayerMovementServiceTests.cs` | modifié | tests du double saut |

### Types et signatures
```csharp
[CreateAssetMenu(menuName = "Project/Configs/Jump Config")]
public sealed class JumpConfig : ScriptableObject
{
    [SerializeField, Min(0f)] private float _jumpHeight = 2.5f;
    [SerializeField, Range(0, 3)] private int _extraJumps = 1;
    [SerializeField, Range(0.1f, 1f)] private float _extraJumpHeightRatio = 0.8f;

    public float JumpHeight => _jumpHeight;
    public int ExtraJumps => _extraJumps;
    public float ExtraJumpHeightRatio => _extraJumpHeightRatio;
}

public struct JumpState
{
    public bool IsGrounded;
    public int ExtraJumpsLeft;
}

// PlayerMovementService : signature existante conservée
public bool TryJump(ref JumpState state, out float jumpVelocity);
public void OnGrounded(ref JumpState state);
```

### Configuration
| Champ | Type | Défaut | Unité / bornes | Où |
|---|---|---|---|---|
| `_jumpHeight` | `float` | `2.5` | mètres, ≥ 0 | `JumpConfig` |
| `_extraJumps` | `int` | `1` | 0 à 3 | `JumpConfig` |
| `_extraJumpHeightRatio` | `float` | `0.8` | 0,1 à 1, fraction de `_jumpHeight` | `JumpConfig` |

### Comportement
1. Au sol, `TryJump` renvoie `true` et une vitesse `sqrt(2 × g × JumpHeight)`, `g` = `Physics.gravity.y` en valeur absolue.
2. En l'air avec `ExtraJumpsLeft > 0`, `TryJump` renvoie `true`, décrémente `ExtraJumpsLeft`, vitesse `sqrt(2 × g × JumpHeight × ExtraJumpHeightRatio)`.
3. En l'air avec `ExtraJumpsLeft == 0`, `TryJump` renvoie `false` et `jumpVelocity = 0`.
4. `OnGrounded` remet `ExtraJumpsLeft` à `ExtraJumps` et `IsGrounded` à `true`.
5. `ExtraJumps = 0` reproduit exactement le comportement actuel.

### Intégration
`JumpConfig` enregistré dans `GameplayLifetimeScope` par `RegisterInstance`, champ sérialisé
`_jumpConfig` sur le scope. `PlayerMovementService` le reçoit par constructeur. Aucun nouvel input :
le bouton de saut existant (`InputActions.Jump`) déclenche les deux sauts.

### Contraintes
Aucune allocation par frame dans `TryJump`. C# 9. Règles `unity-csharp-dev`.

### Observabilité
Sonde `player` existante (`y`, `grounded`). Aucune nouvelle sonde ni commande.

## Critères d'acceptation
- [ ] **CA-1** — Étant donné le personnage en l'air après un saut et `ExtraJumps = 1`, quand le joueur appuie sur saut, alors il remonte avec la vitesse du comportement 2.
- [ ] **CA-2** — Étant donné le personnage en l'air ayant déjà utilisé son saut supplémentaire, quand le joueur appuie sur saut, alors rien ne se passe.
- [ ] **CA-3** — Étant donné le personnage qui retouche le sol, quand il saute de nouveau, alors il dispose encore de `ExtraJumps` sauts en l'air.
- [ ] **CA-4** — Étant donné `ExtraJumps = 0`, alors le saut se comporte comme avant ce ticket.

## Scénarios de test
| ID | Type | Test | Données / étapes | Résultat attendu | Couvre |
|---|---|---|---|---|---|
| T-1 | EditMode | `TryJump_InAirWithExtraJumpLeft_ReturnsTrueAndDecrements` | `IsGrounded = false`, `ExtraJumpsLeft = 1`, `JumpHeight = 2.5`, ratio `0.8`, `g = 9.81` | `true`, `ExtraJumpsLeft = 0`, vitesse ≈ `6.264` (± 0.001) | CA-1 |
| T-2 | EditMode | `TryJump_InAirWithoutExtraJump_ReturnsFalse` | `IsGrounded = false`, `ExtraJumpsLeft = 0` | `false`, vitesse `0`, état inchangé | CA-2 |
| T-3 | EditMode | `OnGrounded_AfterExtraJumps_ResetsCounter` | `ExtraJumps = 2`, `ExtraJumpsLeft = 0` | `ExtraJumpsLeft = 2`, `IsGrounded = true` | CA-3 |
| T-4 | EditMode | `TryJump_ExtraJumpsZero_InAir_ReturnsFalse` | `ExtraJumps = 0`, en l'air | `false` | CA-4 |
| T-5 | EditMode | `TryJump_Grounded_ReturnsGroundVelocity` | au sol, `JumpHeight = 2.5`, `g = 9.81` | `true`, vitesse ≈ `7.004` (± 0.001) | CA-4 |
| T-6 | Playtest | `issue-42-ca1` | arène, joueur au sol ; `press space`, `wait 700`, `press space` | `player.y > 4.5` sous 900 ms | CA-1 |
| T-7 | Playtest | `issue-42-ca2` | arène, joueur au sol ; `press space`, `wait 700`, `press space`, `wait 640`, `press space`, `wait 300` | `player.y < 5.0` | CA-2 |

## Hors périmètre
- Animation, son et particules du double saut.
- Saut mural, coyote time, buffer d'input.
- Changement de la gravité ou du contrôle en l'air.

## Actions dans l'éditeur
- [ ] Créer l'asset `Assets/_Project/Configs/JumpConfig.asset` (menu Project/Configs/Jump Config).
- [ ] L'assigner au champ `Jump Config` du `GameplayLifetimeScope` de la scène `Level01`.

## Définition de terminé
- [ ] Tous les CA cochés, chaque T passe (EditMode verts, scénarios T-6 et T-7 verts).
- [ ] Compilation Unity sans erreur ni nouveau warning.
- [ ] Aucun fichier hors de la table « Fichiers », sauf les `.meta` générés.
~~~

Pourquoi c'est prêt pour haiku :
- Les chemins sont exacts, les signatures données, les valeurs chiffrées : rien à inventer.
- Chaque CA a son test, avec une valeur attendue calculée (`sqrt(2 × 9.81 × 2.5 × 0.8)`).
- « Hors périmètre » empêche l'agent d'ajouter des animations ou un coyote time.
- Les actions d'éditeur sont séparées et nomment l'asset, le scope et le champ.
- T-6 et T-7 se traduisent tels quels en scénarios PlaytestDriver : arène, touches, assert.
