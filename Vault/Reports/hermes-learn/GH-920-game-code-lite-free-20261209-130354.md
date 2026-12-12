# Rétrospective d'apprentissage — GH-920 (game-code-lite-free)

## Contexte

Ticket `GH-920` (PixelHood, "feat(audio): câbler les sons de télégraphe du Grand-duc"), flow `game-code-lite-free`, pipeline `unity-implement-lite-free`, run `20261209-113217-43e4`. Statut final : `failed`, étape `implement`, détail `pipeline run failed`.

## Chronologie et preuves

- Flow démarré 11:32:06 UTC. `claim`, `worktree` (base `6249b3e`, branche `feat/GH-920`) et `branch` terminés à 11:32:15.
- Run natif `implement` démarré 11:32:35, session Hermes `b4cc7234-25d3-4da8-b788-4e047ceeba31`.
- Étape `executor` échouée 12:03:05 UTC après 30 min 30 s ; flow `failed` à 12:03:53.
- `run-state.json` : stage `executor` status `cancel`, `outputs` vide, `tokens_billable: 0`, `by_model: {}`.
- `native-run.json` : stage `failed`, raison `session failed: admitted_turn_failed`, aucun `reply.md`.
- Dossier de stage `20261209-113217-43e4/executor/` vide. Aucun artefact de revue, de diagnostic ou de résultat.
- `bug-history.json`, `test-infra.json`, `shared-patterns.json` : `[]`. `pr-status.json` : `null`. `unity-status.json` : aucun Editor, aucune compilation.
- `daemon.err.log.tail` : uniquement des requêtes de santé lentes (`/api/settings/providers`, `/api/usage/provider-quotas`, `/api/sessions/unified`) ; aucune erreur de turn.

## Interprétation

Le run n'a jamais produit de travail : zéro token facturable, zéro fichier de sortie, zéro réponse de modèle. L'échec est au niveau de la session/turn du provider (`admitted_turn_failed`), pas un échec de code, de test, de revue ou d'implémentation. Le message provient de la couche turn du provider, pas de l'Rust AIDP — le skill `aidp-flow-triage` l'indique déjà. Aucun transcript de session n'est disponible dans le bundle, donc aucune cause fine (modèle, outil, permission) ne peut être établie sans lire `D:/AIDP/gateway/sessions/b4cc7234-25d3-4da8-b788-4e047ceeba31.events.jsonl` en lecture seule.

## Leçons retenues

Aucune. Aucun comportement d'agent n'est observable : rien n'a été écrit, testé ni relu. Une leçon sur un agent qui n'a pas agir serait une invention.

## Skills modifiées

Aucune.

Vérification d'équivalence : le cas exact — `session failed: admitted_turn_failed` dans `native-run.json`, dossier de stage vide, absence de `reply.md` — est déjà couvert par `aidp-flow-triage` (procédure, point 3) : ne pas chercher `admitted_turn_failed` dans `src/aidp`, récupérer l'UUID dans `sessionIds`, lire `gateway/sessions/<uuid>.events.jsonl`, vérifier l'adéquation des permissions d'outils (exemple `hermes-agy` / DirectSDK). Le principe « un stage qui échoue avant de produire des artefacts laisse son dossier vide : enregistrer l'absence plutôt que reconstituer » figure aussi dans la même procédure. Ajouter une règle serait dupliqué, pas nouveau.

## Leçons écartées

- Le rôle `hermes-free` et la variante benchmark `lite-free` : propres au ticket/benchmark, pas réutilisables pour un ticket réel.
- La durée de 30 min 30 s : sans transcript, l'établir comme cause serait spéculatif.
- `max_stage_retries: 0` / `on_item_failure: pause` : décision de configuration du pipeline, hors périmètre des skills Hermes, et déjà paramétrée par l'utilisateur.
- Toute analyse de code, de test ou de PR : il n'y a rien à analyser.

## Suite

Pour clorer le run, lire le journal d'événements de la session ci-dessus en lecture seule ; cela reste l'étape de triage, pas une leçon de skill. Aucune modification n'a été faite dans `W:/PixelHood`, `W:/wt`, `D:/AIDP/src`, ni dans les tickets, flows ou mémoire AIDP. Seul ce rapport a été écrit.