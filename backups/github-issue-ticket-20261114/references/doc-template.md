# Gabarit du corps d'issue — route `doc`

Lu par le flow `game-doc` : `doc-write` (demande, `CA-n`, plan de lecture par l'index de la BIBLE) et
`doc-review` (canon, conventions, chiffres, structure, puis chaque critère prouvé par fichier et
ligne). Aucun test Unity. Les sections suivent cet ordre. Une section sans contenu reste avec la
mention « Aucun. ». Supprime seulement les commentaires `<!-- -->`.

Règles :
- Le périmètre est la documentation : `.claude/BIBLE/`, `Docs/`, ROADMAP. Code, scène, asset ou LDtk :
  autre route.
- `01_canon` l'emporte, puis le document propriétaire du sujet (`04_regle_de_conflit`). Une
  contradiction se note dans `99_revue_critique/`, jamais effacée.
- Une proposition qui change le canon reste marquée `[proposition hors canon]` et n'entre jamais dans
  `01_canon/` sans décision du directeur de projet.
- Garde les identifiants (`M<n>`, `B<n>`, `R<n>_<nn>_<role>`, `A<n>`, `E-B<n>-<nn>`, `BEAT-<nn>`) et les
  marqueurs d'état.

~~~markdown
## Contexte
<!-- 2 à 4 phrases : pourquoi ce changement, ce qui existe déjà. Issues liées (`Voir #8`). Une dépendance va sur la dernière ligne du corps : `Dépend de #12.` -->

## Objectif
<!-- Une phrase : ce que le lecteur trouvera une fois le ticket fait. -->

## Documents
| Fichier | Statut | Changement |
|---|---|---|
| `.claude/BIBLE/06_maps_biomes/…` | modifié | section à ajouter ou à corriger |

## Canon à respecter
<!-- Faits qui lient le texte, avec leur source (`01_canon` §…), et document propriétaire du sujet. -->

## Contenu attendu
<!-- Règles numérotées : chaque point à écrire, avec ses identifiants et ses chiffres. -->
1. …

## Critères d'acceptation
<!-- Vérifiables par lecture d'un fichier et d'une ligne. -->
- [ ] **CA-1** — Étant donné le document modifié, quand on lit la section `…`, alors elle indique ….
- [ ] **CA-2** — Étant donné chaque identifiant cité, quand on le cherche, alors il existe dans son document propriétaire.

## Scénarios de test
| ID | Type | Outil | Données / étapes | Résultat attendu | Couvre |
|---|---|---|---|---|---|
| T-1 | Contrôle | lecture | section `…` du document | contient … | CA-1 |
| T-2 | Contrôle | `grep` | identifiants cités | au moins une définition chacun | CA-2 |

## Hors périmètre
- …

## Actions dans l'éditeur
Aucun.

## Définition de terminé
- [ ] Tous les CA cochés, chaque T passe.
- [ ] Une section « Questions ouvertes » termine chaque document modifié ; aucun lien mort.
- [ ] Aucun fichier hors de la table « Documents », sauf `99_revue_critique/` pour une contradiction notée.
~~~
