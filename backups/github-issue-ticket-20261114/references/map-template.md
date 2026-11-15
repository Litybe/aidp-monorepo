# Gabarit du corps d'issue — route `map`

Lu par le flow `game-map` : `map-produce` (salles, régions, capacités, verrous, identifiants de la
BIBLE, `CA-n`), `map-review` (solvabilité, sauts, BIBLE, puis chaque critère prouvé par script) et
`map-test` (import dans Unity, traversée porte à porte). Les sections suivent cet ordre. Une section
sans contenu reste avec la mention « Aucun. ». Supprime seulement les commentaires `<!-- -->`.

Règles :
- Identifiants de la BIBLE (`R<n>_<nn>_<role>`, `B<n>`, `A<n>`), tailles en modules de 512 × 300 px
  (64 × 38 cellules). Le canon l'emporte : cite-le, ne le réinvente pas.
- Le pipeline peint seulement ce qui existe dans le `.ldtk` : un calque, une valeur IntGrid ou un enum
  manquant est une issue `dev` à part.
- Un `CA` de déplacement ou d'accès à une salle devient un scénario de traversée. Il échoue si une
  sonde ou une commande manque : vérifie `[PlaytestProbe(...)]` et `[PlaytestCommand(...)]` sous
  `Assets/Scripts/Playtest/`.

~~~markdown
## Contexte
<!-- 2 à 4 phrases : pourquoi cette zone, ce qui existe déjà. Sections de la BIBLE
(`01_canon`, `06_maps_biomes`), issues liées (`Voir #8`). Une dépendance va sur la dernière ligne du corps : `Dépend de #12.` -->

## Objectif
<!-- Une phrase : la zone jouable une fois le ticket fait. -->

## Salles
| Id | Rôle | Région | Taille (modules) | Capacité requise | Ennemis | Portes |
|---|---|---|---|---|---|---|
| `R1_04_hub` | hub | R1 | 2 × 1 | aucune | 2 | vers `R1_03_couloir`, `R1_05_secret` |

## Graphe
<!-- Dans `Docs/MapDesign/world_graph.json` : arêtes ajoutées, verrous, clés, capacités, sauvegardes,
boucles et raccourcis. -->

## Canon à respecter
<!-- Faits qui lient les salles : noms, tailles, nombre d'ennemis, biome, ordre des capacités, avec leur
source (`01_canon` §…). -->

## Critères d'acceptation
- [ ] **CA-1** — Étant donné le graphe et `Assets/MAP_LDTK/Map1.ldtk`, quand on lance `validate_graph.py --ldtk`, alors il rend 0 FAIL.
- [ ] **CA-2** — Étant donné les salles livrées, quand on lance `room_metrics.py --all --graph`, alors il rend 0 FAIL.
- [ ] **CA-3** — Étant donné le joueur à la porte ouest de `R1_04_hub`, sans capacité, quand il traverse la salle, alors il atteint la porte est sans perdre de points de vie.

## Scénarios de test
| ID | Type | Outil | Données / étapes | Résultat attendu | Couvre |
|---|---|---|---|---|---|
| T-1 | Script | `validate_graph.py` | graphe et `.ldtk` de la PR | 0 FAIL, chaque WARN expliqué | CA-1 |
| T-2 | Script | `room_metrics.py`, `ldtk.py validate` | `--all --graph` | 0 FAIL | CA-2 |
| T-3 | Playtest | scénario `issue-<n>-ca3` | téléport à la porte ouest, aucune capacité, traversée | joueur au-delà de la porte est, points de vie inchangés | CA-3 |

## Hors périmètre
- Câblage Unity (règles U1 à U6, `BoundsCam`, `PlayerSpawn`), listé dans la PR.
- Code, scènes, prefabs.

## Actions dans l'éditeur
<!-- Ce qui doit être câblé pour que les T Playtest passent, sinon « Aucun. ». -->

## Définition de terminé
- [ ] Tous les CA cochés, chaque T passe.
- [ ] Aucun FAIL de `validate_graph.py`, `room_metrics.py` ou `ldtk.py validate`.
- [ ] Rendus PNG du monde et de chaque salle sous `Docs/MapDesign/renders/`.
~~~
