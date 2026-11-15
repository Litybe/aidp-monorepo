# Gabarit du corps d'issue — route `dev`

Route `pixelart` : `pixelart-template.md`.

Les sections suivent cet ordre. Une section sans contenu reste avec la mention « Aucun. », pour
que l'implémenteur sache qu'elle a été pensée. Supprime seulement les commentaires `<!-- -->`.

Le flow `game-code` s'appuie sur ces titres : la table « Fichiers », les signatures et les valeurs
cadrent le plan de `unity-implement`, « Hors périmètre » lui est interdit, `unity-review` contrôle
chaque `CA-n`, `T-n`, action et exclusion, `unity-test` joue un scénario par `CA-n`. Ne les renomme pas.

~~~markdown
## Contexte
<!-- 2 à 4 phrases : pourquoi ce ticket, ce qui existe déjà, pour qui. Liens vers les contextDocs
et les issues liées (`Voir #8`). Une dépendance va sur la dernière ligne du corps : `Dépend de #12.` -->

## Objectif
<!-- Une phrase : le résultat observable une fois le ticket fait. -->

## Description technique

### Fichiers
| Fichier | Statut | Rôle |
|---|---|---|
| `Assets/_Project/Scripts/Configs/JumpConfig.cs` | nouveau | ScriptableObject des réglages de saut |
| `Assets/_Project/Scripts/Services/PlayerMovementService.cs` | modifié | applique le double saut |

### Types et signatures
<!-- Interfaces, méthodes publiques, events, avec leurs paramètres et retours. Pas de corps. -->
```csharp
public interface IJumpService
{
    bool TryJump(JumpContext context);
}
```

### Configuration
<!-- Chaque valeur réglable : nom, type, défaut, unité, bornes, où elle vit. -->
| Champ | Type | Défaut | Unité / bornes | Où |
|---|---|---|---|---|
| `extraJumps` | `int` | `1` | 0 à 3 | `JumpConfig` |

### Comportement
<!-- Règles numérotées, y compris les limites et les erreurs. Une règle = une phrase vérifiable. -->
1. …

### Intégration
<!-- Enregistrement DI (LifetimeScope), events à émettre ou écouter, données à persister, shaders et
propriétés de material, inputs. -->

### Contraintes
<!-- Performance (allocation par frame, budget GPU), plateformes, compatibilité de sauvegarde,
conventions à respecter (unity-csharp-dev, unity-shader-hlsl). -->

### Observabilité
<!-- Sondes `[PlaytestProbe]` et commandes `[PlaytestCommand]` qui prouvent chaque CA : existantes, ou
à créer sous `Assets/Scripts/Playtest/` (alors aussi dans « Fichiers »). -->

## Critères d'acceptation
- [ ] **CA-1** — Étant donné …, quand …, alors ….
- [ ] **CA-2** — … `needs-feel-check` <!-- seulement si aucune sonde ne peut trancher -->


## Scénarios de test
| ID | Type | Test | Données / étapes | Résultat attendu | Couvre |
|---|---|---|---|---|---|
| T-1 | EditMode | `TryJump_InAirWithExtraJumpLeft_ReturnsTrue` | `extraJumps = 1`, en l'air, 0 saut utilisé | `true`, sauts restants = 0 | CA-1 |
| T-2 | Playtest | `issue-<n>-ca1` | arène ; `press space`, `wait 700`, `press space` | `player.y > 4.5` sous 900 ms | CA-1 |

## Hors périmètre
- …

## Actions dans l'éditeur
- [ ] <!-- créer l'asset, assigner la référence, poser le composant : chemin de l'asset, GameObject, composant, champ -->

## Définition de terminé
- [ ] Tous les CA cochés, chaque T passe (EditMode et PlayMode verts, scénarios Playtest verts).
- [ ] Compilation Unity sans erreur ni nouveau warning ; shaders sans erreur s'il y en a.
- [ ] Aucun fichier hors de la table « Fichiers », sauf les `.meta` générés.
~~~

## Variante bug

Remplace « Objectif » par trois sections, avant la description technique :

```markdown
## Reproduction
1. Scène `<scène>`, <état de départ>.
2. <action>.

## Résultat observé
<ce qui se passe, avec log ou capture si utile>

## Résultat attendu
<ce qui doit se passer, chiffré>
```

La description technique nomme la cause si elle est connue (`fichier:ligne`), sinon les fichiers
suspects et ce qu'il faut vérifier. Un scénario de test reproduit le bug et échoue avant le
correctif (test de non-régression). Le label `bug` lance ce test en premier : EditMode si le bug vit
dans un service ou un modèle, scénario `issue-<n>-repro` s'il n'apparaît qu'à l'exécution.

## Variante tâche technique

Refactoring, performance, outillage : « Objectif » dit le gain mesurable (allocation par frame à
0, temps de chargement < 2 s). Un CA garantit que le comportement visible ne change pas, avec les
tests existants à garder verts.
