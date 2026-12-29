# Comment diagnostiquer et reprendre un flow en échec ou bloqué ?

## Où voir pourquoi un flow a échoué ?

```bash
aidp flow list                  # tous les runs de flow connus du daemon
aidp flow status GH-<n>         # état stocké (JSON) : étape courante, statut, raison, détail, outputs
aidp ticket list --status blocked
aidp ticket log
```

Le daemon doit tourner (`--url` pour en viser un autre). `GET /api/flows/<KEY>/journal` donne les transitions.
`aidp status` liste les runs de pipeline du vault, pas les runs de flow. Une étape `pipeline` en échec porte
`pipeline run failed: <raison>` ; le daemon journalise la même raison avec `run_id`, `stage` et `session_id`
(voir [operations.md](operations.md#où-sont-les-logs-)).

## Que veulent dire les statuts d'un flow ?

| Statut | Sens | Quoi faire |
|---|---|---|
| `running`, `pausing` | En cours ; `pausing` s'arrête après l'étape courante. | Attendre. |
| `paused` | En pause. | `aidp flow resume <KEY>` |
| `waiting_human` | Une décision est attendue. | `aidp flow approve <KEY> <STEP>` (`--reject` pour refuser) |
| `waiting_external` | Attente d'un budget, d'une ressource (`unity-editor`) ou d'une sonde. | Voir la raison de l'étape. |
| `failed` | Erreur technique. | Corriger la cause, puis `retry`. |
| `escalated` | Un humain doit regarder : boucle épuisée, erreur métier, refus. | Corriger la cause, puis `retry`, ou `abort`. |
| `done`, `aborted` | Terminé. | |

## Comment reprendre ?

`<STEP>` est l'étape courante donnée par `status` ; une autre étape est refusée.

| Commande | Effet |
|---|---|
| `aidp flow retry <KEY> <STEP>` | Rejoue une étape en échec ou escaladée. Un pipeline resté `paused` reprend là où il s'est arrêté ; sinon il repart du premier stage. |
| `aidp flow skip <KEY> <STEP>` | Saute l'étape. Refusé sur une porte rejetée, et sur une porte humaine suivie d'un merge. |
| `aidp flow verdict <KEY> <STEP> --ok` | Rend le verdict d'une étape qui l'attend (sans `--ok` : négatif ; `--report TEXTE`). |
| `aidp flow pause <KEY>` / `resume <KEY>` | Suspend après l'étape courante / reprend. |
| `aidp flow abort <KEY>` | Annule la session en cours. Le worktree et la PR sont gardés. |
| `aidp flow start <KEY> --flow <ID>` | Nouveau run, après `abort`. |

Un run garde la définition avec laquelle il a démarré : `retry` ne prend pas un flow corrigé depuis. Il faut avorter et
relancer. Le daemon lit les templates sous `AIDP_SKILL_ROOT` (`D:\AIDP\skill`) : un correctif demande le merge puis
`git pull --ff-only` dans `D:\AIDP`.

## Que faire d'un ticket bloqué selon son label ?

| Label ou raison | Sens | Reprise |
|---|---|---|
| `aidp:triage`, `needs-refine` | Pas de critère `CA-n`. | Compléter le corps de l'issue, remettre `aidp:ready`. |
| `aidp:triage`, `needs-routing` | Aucune règle de routage. | Ajouter un label de route, ou corriger `routing.yaml` puis `aidp ticket route --from-unrouted`. |
| `aidp:blocked` | Flow escaladé ou ticket bloqué. | Lire `flow status`, corriger, `retry` ; sinon `abort` puis `aidp:ready`. |
| `aidp:skip` | Jamais lancé. | Changer le label. |

`aidp:ready` relance la voie de développement depuis le début ; `aidp:to-test` envoie seulement à la voie de test.
Pour déplacer un ticket à la main (`ready`, `review`, `to-test`, `testing`, `merge`, `blocked`, `done`) :
`POST /api/tickets/:key/force` ou « Forcer vers… » sur le board ([Forced move](../src/aidp/docs/tickets.md#forced-move)).

Ticket traité hors du daemon : poser `aidp:done`, sinon la synchro ne le tient pas pour livré.

## Et le pipeline doctor ?

Le daemon ouvre un incident sur un flow `failed` ou `escalated`, un run en pause ou une attente trop longue ; il peut
rejouer l'étape ou remettre le ticket en file, 2 enquêtes par ticket sur 24 h par défaut. Il ne merge pas de lui-même et
n'approuve aucune étape humaine. Détail : [doctor.md](../src/aidp/docs/doctor.md).
