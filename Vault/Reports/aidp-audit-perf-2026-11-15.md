---
type: audit
sujet: performance aidp
date: 2026-11-15
base: main b8b5da4 (après PR #14, index des runs en SQLite)
methode: lecture statique (graphify + lecture de code), 6 zones, aucune mesure runtime
---

# Audit performance aidp — 2026-11-15

Contexte : tout tourne sur D:, un HDD SATA 7200 tr/min. Mesuré : ~12 ms par ouverture de fichier à froid (13 k fichiers de `Pipelines` = 184 s, 1 800 sessions = 22 s). Le serveur HTTP sert déjà chaque requête dans son propre thread : la lenteur ne vient pas d'un manque de multi-threading. Elle vient de trois défauts récurrents :

1. **Le disque sert de base de données.** Les routes et les boucles relisent des dossiers entiers (tickets, flows, runs) à chaque appel, sans cache ni index, alors que SQLite est déjà disponible.
2. **Lectures N+1 et clones complets.** On relit tout un index pour en tirer une seule entrée, et on clone les 1 800 sessions pour n'en garder qu'une partie (ou juste leur nombre).
3. **Le desk s'inflige lui-même ses lenteurs.** Les événements SSE déclenchent des rafales de rechargements dans une file unique de 4 workers, avec un timeout total de 8 s.

Les coûts indiqués sont des estimations à partir du code, sans profilage. À valider avec un log des requêtes lentes (voir P0-1).

## Top 15 des priorités

| # | Gravité | Où | Problème | Correction minimale |
|---|---|---|---|---|
| P0-1 | — | `aidp-gateway/src/http.rs` `handle` | Aucune mesure : on optimise à l'aveugle | `tracing::warn!` de toute requête > 500 ms (route + durée) |
| P0-2 | critique | `runs.rs:134-226` `collect_candidates_in` (`GET /sessions/:id/run`, `dispatcher.rs:2280,2919`) | Lit jusqu'à 50 `run-state.json` par dossier de feature pour retrouver un seul run : des centaines d'ouvertures par clic, 5-30 s | Chercher le run dans `vault_index` (SQLite), ne scanner qu'en cas d'absence |
| P0-3 | haute | `aidp-tickets/src/store.rs:155-210,645-686` `list`/`collect_notes` | `read_to_string` de **chaque** note, terminées incluses (`peek_status` ne fait qu'éviter le parsing YAML). Appelé par `/tickets`, `/tickets/costs`, `/worktrees`, 4 à 6 fois par tick du dispatcher, et à chaque sauvegarde (`reindex`) | Cache mémoire `path -> (mtime, len, Ticket)` dans `TicketStore` : un scan ne fait plus que des `stat`. Archiver les tickets Done/Cancelled hors des dossiers de service |
| P0-4 | haute | `aidp-tickets/src/store.rs:312,517` `reindex()` | Chaque sauvegarde d'un ticket relit et parse tout le store, puis réécrit les `_*.md` : 500 notes ≈ 6 s par sauvegarde, coût quadratique en synchronisation massive | Mettre à jour uniquement le ticket sauvegardé dans le cache P0-3, et regrouper `index::refresh` |
| P0-5 | haute | `desk/src/realtime.rs:427` + `store.rs:102,154` | Chaque événement SSE marque 4 à 7 clés comme périmées, sans debounce. Un run actif relance `TICKET_LIST` et `GATEWAY_STATUS` en continu, ce qui sature les 4 workers et bloque les clics | Coalescer les clés sur tout le lot d'événements, et ne pas relancer une clé chargée il y a moins de 2 s |
| P0-6 | haute | `desk/src/api/jobs.rs:14-52`, `client.rs:102,233` | File FIFO unique, 4 workers, sans priorité ni annulation. Timeout **total** de 8 s | Deux pools (lecture / actions), priorité à la page affichée, suppression des jobs orphelins, `timeout_read` à la place du timeout total |
| P1-1 | haute | `sessions.rs:1346-1357` `update()` | Réécrit tout le `{id}.json` (JSON indenté, tmp + remove + rename) à **chaque** message et à chaque bloc d'outil, même quand rien n'a changé : 400 réécritures pour 200 appels d'outils | Indicateur « modifié » et écriture regroupée (1-2 s ou fin de tour), JSON compact |
| P1-2 | haute | `sessions.rs:1363-1370` `push_event` + `store.rs:70-86` | Ouvre, écrit et ferme `events.jsonl` à chaque événement. Les `tool_result` ne sont pas tronqués, et `live.events` grossit sans limite | Un `BufWriter` par session vivante, vidé toutes les 200 ms. Tronquer les `tool_result` à ~64 Ko sur disque |
| P1-3 | haute | `http.rs:1907-1946` `session_stream` + `sessions.rs:2800` `events()` | Toutes les 250 ms, clone complet du `Vec` d'événements pour chaque onglet ouvert : plusieurs Mo par seconde | `events_since(id, n)` qui ne copie que la fin, réveil par le bus ou une Condvar |
| P1-4 | haute | `flows/` : `executor.rs:260` `index_get`, `mod.rs:431,630`, `ticket_flow_summary.rs:21-50`, `store.rs:109-191` | Lectures N+1 de `index.json` (relu et parsé pour chaque flow), toutes sous l'`IO_GUARD` **global**. `save_state` réécrit 3 fichiers à chaque étape, et `index.json` grossit sans limite | Index en mémoire (écriture différée), utiliser les `IndexEntry` déjà chargées, un verrou par clé de flow |
| P1-5 | haute | `native_runs/mod.rs:572-601` `list`/`get`/`wait_for` | `list()` relit l'index pour chaque run (O(N²)) sous `INDEX_GUARD`, `wait_for` relit index et état à chaque poll, et l'index n'est jamais purgé | Lire l'index une seule fois, mettre en cache la vue des runs terminés (immuables) |
| P1-6 | haute | `sessions.rs:2772` `search` (via `list(…, 100_000)`) : `/usage`, `/cost/anomalies`, `/tickets/costs`, `/tickets/:key/cost`, `/gateway/status`, `/health` | Clone profond de ~1 800 `SessionRecord` sous le verrou de l'index, parfois juste pour `.len()` | `with_records(|iter| …)` qui emprunte sans cloner, plus `count()` et `count_by_status()`. Ne cloner que les `limit` résultats gardés |
| P1-7 | haute | `health.rs:498-521` (`GET /health`) | Lance `aidp doctor` à **chaque** appel en production, et `dir_size(state_dir)` parcourt tout le dossier d'état | Passer par `cached(…, PROBE_CACHE_TTL)` comme la sonde de login, et mettre `dir_size` en cache 60 s |
| P1-8 | haute | `vault_index.rs:430` `refresh_ticket` appelé par `GET /tickets/:key/cost` | **Introduit par la PR #14** : `force=true` relit tous les runs du ticket à chaque ouverture de l'overview, et clone toute la map `dirs` | `force=false` pour cette route (réutilise les runs dont la signature n'a pas changé). Garder `force=true` pour les plafonds |
| P1-9 | haute | `doctor/mod.rs:220-243` (toutes les 60 s) | Lit `state` et `runtime` de **tous** les flows, terminés compris, avant de les filtrer | Filtrer sur `status` dans l'index avant de charger |

## Par zone

### Routes HTTP (`aidp-gateway/src/http.rs`)
- **`route_caches` ne couvre que `/worktrees` et `/memory`.** Un cache stale-while-revalidate (motif de `swr_cache.rs`) invalidé par les événements du bus (ticket sauvegardé, session terminée) réglerait d'un coup `/tickets`, `/inbox`, `/tickets/costs`, `/usage` et `/automation-runs`.
- **`TicketStore::open`** (`aidp-tickets/store.rs:83-102`) : deux `create_dir_all`, un `exists` et le parsing YAML de `config.yaml` et du routing, à chaque requête et plusieurs fois par tick. Mettre en cache selon le mtime ; créer les dossiers une seule fois au démarrage.
- **`cost_routes.rs:30-44,105-112` `route_of_key_in`** : ouvre le store, parcourt les dossiers et parse une note pour chaque ticket. Faire un seul `list` et construire une map `clé -> route`.
- **`/inbox`** (`http.rs:2802`) : 5 lectures disque et un gros clone par appel. `pr_attention.json` n'est jamais purgé.
- **`automations.rs:881` `list_runs`** : parse jusqu'à 8 Mo de `runs.jsonl` par appel alors que `self.runs` est déjà en mémoire. Servir depuis la mémoire.
- **`/sessions/:id/changes`** (`changes.rs:291-334`) : 4 processus lancés en série (`git status`, `diff`, `branch`, `gh pr view` réseau), sans cache. Les lancer en parallèle, mettre `gh` en cache 30-60 s.
- **`/tickets/:key/cost/detail`** (`issue_cost.rs:238`) : reparcourt `Pipelines` alors que `vault_index` a déjà `stage_rows` et `pixellab_of`.
- **`/tickets/:key/worktree`** et `list_worktrees` : un `git worktree list` par projet, lancé en série, puis un `git status` par worktree sans plafond.
- **`/sessions`** : envoie les `SessionRecord` complets (prompt, inputs), sérialisés deux fois (`json!` → `Value` → `String`). Prévoir une projection résumée.

### Boucles d'arrière-plan
- **Tick du dispatcher (60 s)** : 4 à 6 scans complets du store de tickets (P0-3). En faire un seul par tick, partagé entre `build_plan`, `worktree_holders` et `probe_native_runs`.
- **`flows/recovery.rs`** : `reconcile_all` tourne toutes les 60 s **et** à chaque `session.ended`, sans regroupement. Mettre un drapeau « tick en attente » avec 2 à 5 s d'écart minimum, et ne réconcilier que le flow concerné.
- **`sessions.rs:1313` `AGENT_EVENT_POLL` 10 ms** : `try_recv` + `sleep`, soit 100 réveils par seconde et par session. Passer à `recv_timeout(250 ms)`. Pareil pour `CHILD_EXIT_POLL` (100 ms), qui prend un mutex à chaque tour.
- **`flows/executor.rs:57` `LOCK_POLL` 25 ms**, `PROCESS_POLL` 20-25 ms : 40 à 50 tentatives de verrou fichier par seconde sur le HDD. Augmenter l'attente progressivement (100 puis 250 ms).
- **`unity_status.rs:45`** : PowerShell `Get-CimInstance` (0,5 à 1,5 s) toutes les 5 s quand l'écran est consulté. Passer le TTL à 30-60 s ou énumérer les processus sans lancer PowerShell.
- **`dispatcher.rs:2477` `probe_reviews`** : un `gh pr view` par ticket en revue, en série, sur le thread du tick (pendant ce temps les ticks manuels répondent `busy`). Le cache `squad_prs` a déjà ces données.
- **`ticket_sync.rs:109` `after_tick`** : pousse les labels de tous les tickets miroirs toutes les 60 s, même sans changement. Ne pousser que les tickets marqués modifiés.
- Faible : la boucle `automations` toutes les 5 s pourrait attendre jusqu'à la prochaine échéance ; `sweep_worktrees` retarde le premier tick ; `spawn_attention_pass` n'est pas dédoublonné.

### Stockage
- **Démarrage** (`sessions.rs:1129`) : les ~1 800 `.json` sont parsés en série, soit ~20 s de démarrage bloqué. Charger les sessions récentes ou non terminées, le reste à la demande (ou une table SQLite de résumés).
- **`events()` d'une session terminée** : relit jusqu'à 8 Mo à chaque ouverture. Prévoir `limit`/`since`.
- **`rate_limit.jsonl`** (`usage.rs:45-64`) : lu en entier (jusqu'à 8 Mo) pour n'en garder que `.last()`, jamais tourné. Lire seulement le dernier bloc et faire tourner le fichier à 1 Mo.
- **Journal des flows** (`flows/store.rs:118-155`) : une ouverture par ligne sous l'`IO_GUARD` global, jamais tourné ; `write_report` compte le dossier (`read_dir().count()`) à chaque rapport.
- **`aidp-tickets` `get`/`path_of`** : environ 2 `stat` par dossier de service pour chaque recherche, en N+1. Construire une map `clé -> chemin`.
- **`write_json`/`write_atomic`** : JSON indenté, `ensure_dir` + `exists` + `remove_file` + `rename` à chaque écriture. Sous Windows, `fs::rename` remplace déjà le fichier existant : le `remove_file` est inutile.
- **`aidp-memory`** : SQL reconstruit et préparé à chaque recherche (pas de `prepare_cached`), `chunk_at` en N+1 derrière un seul `Mutex<Connection>`, et `embed_pending` refait un scan depuis le rowid 0 à chaque lot. Corrections : pagination par rowid, PRAGMA `cache_size`/`mmap_size`/`busy_timeout`, connexion séparée en lecture seule.

### Desk (`src/aidp-desk`)
- **P0-5 et P0-6** : la cause principale du message « daemon lent » côté client.
- **`pages/issue/diff_view.rs:20,765`** : recharge le détail de la PR (avec le diff) toutes les 2 s et redessine toutes les 500 ms pendant un batch de revue. Passer à 5-10 s en s'appuyant sur les événements `pr.*`.
- **`pages/issue/activity.rs:80` + `realtime.rs:775`** : clone et reformate tout le flux de lignes à chaque frame, sans `show_rows`. Garder un compteur de version et un cache des lignes, et utiliser `show_rows`.
- **Board** (`pages/board/columns.rs`) : aucune virtualisation, toutes les cartes sont dessinées à chaque frame, et le board est reconstruit en entier à chaque changement d'Arc. Utiliser `show_rows` ou un plafond par colonne. `ui::virtual_list` existe déjà (`ui/mod.rs:318`) mais n'est presque pas utilisé.
- **Terminal** (`pages/terminal/pty.rs:364-431`) : un `painter.text` par cellule (~10 000 par frame), et un `request_repaint` à chaque bloc de sortie, sans limite. Mettre en cache un `LayoutJob` par ligne et limiter à 30-60 Hz.
- **Clones dans le rendu** : `terminal/mod.rs:722-846` clone les listes de sessions et de worktrees à chaque frame ; `pty.rs:239,330` clone `i.events` deux fois par frame.
- **`app.rs:109`** : `notify()` déclenche `store.get(TICKET_LIST)`, donc un rechargement même quand le board n'est pas ouvert.
- **SSE** (`realtime.rs:458`, `client.rs:125`) : avec un timeout de lecture de 5 s, un daemon lent provoque des reconnexions, puis une rafale de rechargements. Passer à 45-60 s.
- Faible : `gc()` et `busy()` parcourent toutes les entrées à chaque frame ; les grosses réponses sont lues entièrement en mémoire (`into_string`) avant le parsing.

### CLI, core et build
Le binaire `aidp` est lancé par les hooks Claude Code à chaque prompt et à chaque subagent : son coût de démarrage se paie en permanence.
- **`memory_hook.rs:116-157`** (Stop, PreCompact, SessionEnd) : relit tout le transcript JSONL depuis le début à chaque tour (10-50 Mo en fin de session, 100-500 ms), puis réécrit la note de journal même si rien n'a changé. Sauvegarder la position de lecture (offset) dans le ledger, et ne pas réécrire un texte identique.
- **`memory_hook.rs:82-98` + `remote_embedder.rs:39-66`** (SubagentStart) : 2 allers-retours HTTP (une sonde puis l'embedding) à chaque lancement de subagent, jusqu'à 800 ms. Recherche lexicale par défaut, ou une seule requête bornée à 200 ms.
- **`memory.rs:480-506` `open`** (chaque prompt) : `create_dir_all`, PRAGMA en écriture (WAL est déjà persistant), vérification des migrations et résolution du vault, soit environ 80-150 ms. Ne fixer les PRAGMA qu'une fois, dans la migration.
- **`aidp-core/src/pipeline.rs:331` `discover`** : parse tous les templates YAML pour trouver un `id`. Essayer d'abord `templates/<id>.yaml`.
- **`lib.rs:152` `migrate_legacy_state`** : avant chaque commande, plusieurs résolutions du vault et du repo git (40-100 ms). Un seul `stat` de `<anchor>/.aidp` suffit à court-circuiter, et le vault peut être résolu une fois dans `Ctx`.
- **`flow unity-refresh`/`unity-focus`** : deux PowerShell lancés en série, script réécrit dans `%TEMP%` à chaque appel, poll toutes les 2 s.
- **Schémas JSON compilés à chaque appel** : `plan.rs:138`, `findings.rs:191`, `native_runs/reply.rs:213`. Les regex sont aussi compilées à chaque appel : `compose.rs:1758`, `verify.rs:55`, `aidp-tickets` (blockers, bug_ticket, github_sync), `github_labels.rs:145`. Les passer en `LazyLock`.
- **Build** : pas de `panic = "abort"` en release, pas de `opt-level` pour les dépendances en dev. Envisager un petit binaire `aidp-hook` pour que les hooks ne chargent pas le gateway entier.

## Ordre de traitement conseillé

1. **Mesurer** : P0-1, le log des requêtes lentes.
2. **Desk** : P0-5 et P0-6. Changement minime, gain immédiat sur le message « daemon lent ».
3. **Cache du store de tickets** : P0-3 et P0-4, plus `TicketStore::open` en cache. Règle d'un coup `/tickets`, `/tickets/costs`, `/worktrees`, le tick du dispatcher et la sauvegarde des tickets.
4. **Lectures de runs** : P0-2 et P1-8, via `vault_index`.
5. **Sessions** : P1-1, P1-2, P1-3 et P1-6 (écritures regroupées, `events_since`, emprunt sans clone).
6. **Flows et native runs en mémoire** : P1-4 et P1-5.
7. **Hooks CLI** : le transcript lu par offset, la sonde d'embedding et le `open` de la mémoire.
8. Le reste : polls, PowerShell, `LazyLock`, profils de build.
