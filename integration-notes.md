# Notes d'intégration (orchestrateur)

## Skill : branche `gamedev/p3-flows` (c40cd5e), NON fusionnée
Ne pas fusionner dans `D:\AIDP\skill` (skill actif) avant que le binaire installé connaisse `resource:`,
`gh.issue_label`, `gh.issue_comment`, `gh.pr_ready` et les sorties C9 : `setup-gamedev.ps1` et doctor
valident les flows.
À corriger à l'intégration :
- `game-code` : il manque l'étape `test_exhausted` (label `blocked` + fin) après la boucle de test.
- Vérifier que le daemon passe `issue` (numéro GH) aux pipelines ; sinon `with: { issue: ... }` dans chaque step pipeline.
- `fail` : vérifier le statut final (escalated vs failed).
- `{{ inputs.track }}` dans `with` et `{{ steps.<id>.outputs.* }}` dans `body` : vérifier le templating.
- `max` littéral `2` (le schéma refuse un gabarit) : garder égal à `settings.max_*_rounds`.
- Dernier tour de revue `need-fix` → corrigé puis pas re-revu → blocked : acceptable ou ajouter une revue finale.
- `unity-test` pousse : `pushes: true` posé.

## Daemon
- `pr` : numéro (C9) ; chemin `pr.json` → `pr_file` (agent p3-outputs).
- Pied de coût : fonction P5 à brancher dans `gh.issue_comment` de P2 (`cost_footer: true`).
- Installer `docs/examples/pixelhood-routing.yaml` (P2) dans le vault réel avec flows `game-*` (après accord).
- Migration des labels GitHub : dry-run seulement ; `-Apply` après accord explicite de l'utilisateur.

## Unity
- Branche du jeu `aidp/playtest-probes` (worktree `D:\AIDP\wt\pixelhood-playtest`) : fusion dans le checkout principal avec l'éditeur ouvert = recompilation ; demander à l'utilisateur.
- `.aidp/` dans le `.gitignore` du jeu.

## RAG
- Embeddings (recherche par sens) : reportés par l'utilisateur le 2026-11-06 (« Plus tard »). V1 = BM25 + graphe graphify. Ne pas reproposer avant la fin des lots.
- Skill P6 fusionné (7440865→merge) : le daemon doit ingérer `memory-proposals.json` des dossiers de stage en fin de run ; `memory-context.md` sortie de `prepare` (clé `memory-context`). Sous-stages `fix`/`recheck` de `art-produce/correction` sans bloc mémoire.
- 2026-11-07 : flows `game-*` corrigés et validés (skill `gamedev/p3-flows` @ 5aca859). Fusion dans `D:\AIDP\skill` seulement APRÈS installation du nouveau binaire dans `D:\AIDPin`. Non vérifié à l'exécution : `{{ }}`, `iteration`, `!(...)` dans `until`, `body` texte → `--body-file` de `gh.issue_comment`.

## GitHub (décisions du 2026-11-07)
- Labels PixelHood migrés (`--apply`) : 11 créés, #229-#233 relabellisés. `aidp:need-fix` reste à supprimer à la main.
- PR Litybe/PixelHood#247 (draft) : branche `aidp/playtest-probes`.
- Dépôts privés : `Litybe/aidp-studio`, `Litybe/aidp-unity` (historique normal) ; `Litybe/aidp-skill` et `Litybe/aidp` publiés SANS l'historique local via `D:\AIDP\sync-github.sh <dépôt> <branche> "<msg>"` (branche locale `github-main`). Ne jamais `git push` l'historique de `gamedev/*` vers ces deux dépôts.
- `Litybe/aidp` : créer et publier après les vérifs, en retirant d'abord les noms d'employeur de `docs/PLAN-GAMEDEV.md` et `docs/proofs/`.
- Démarrage : dispatcher en pause (choix de l'utilisateur).
- 2026-11-07 : `gamedev/p6-api` prêt (routes /api/memory, /api/rag, SSE memory.*/rag.reindexed, ingestion sur run.ended, réindexation après gh.merge). À fusionner après les vérifs du checkout principal. Restes : `aidp mcp memory` non fait ; pas de rattrapage d'ingestion des runs finis daemon éteint ; `cargo hakari` non vérifié.
- 2026-11-07 : `gamedev/f2-settings` prêt (GET/PUT /api/settings/routing|budget|models, clés YAML snake_case). À fusionner après les vérifs. Reste : `dispatcher.set_paused` réécrit tout `config.yaml` et perd les commentaires → réutiliser `settings_yaml::patch_leaves`.
- 2026-11-07 : le front servi par le daemon envoie `Origin: http://127.0.0.1:3001` → 403 « forbidden origin » sans `AIDP_ALLOWED_ORIGINS`. Contourné par `D:\AIDP\start-daemon.ps1`. Correctif à faire : avec `--ui-dir`, autoriser par défaut l'origine du daemon lui-même (127.0.0.1/localhost:<port>).
- 2026-11-07 : % 5h/7j Claude : seule source officielle = JSON de statusline (`rate_limits.five_hour|seven_day.used_percentage|resets_at`). L'utilisateur a refusé d'installer une statusline : les jauges ne se remplissent que via les `rate_limit_event` des sessions du daemon (émis au changement de statut). Ne pas reproposer ; jamais de lecture du jeton OAuth.
- 2026-11-07 : 1er run réel GH-237 : `implement` échoue en 1 min, « Failed to authenticate: OAuth session expired » — le login de la CLI `claude` (WinGet) a expiré. À améliorer : contrôle d'auth avant lancement (santé `claudeLogin` reste `unknown`) pour bloquer proprement au lieu d'échouer le flow. Hook SessionEnd du plugin caveman en syntaxe bash cassé sous PowerShell (hors aidp).

## Run réel GH-256 (2026-11-08) — à corriger
- Compile gate : `TimeoutSeconds = 170` (package `CompileGate.cs`) et 180 s dans `unity-verify.md` trop courts : une compilation prend 102 s à vide, > 170 s sous charge (cargo en parallèle). Passer à 600 s des deux côtés.
- `GET /api/tickets/:key/cost` renvoie 0 : les runs natifs ne remontent pas leurs tokens par ticket.
- `pixellab-usage.json` : `balanceBefore` est le texte brut de `get_balance` (« generations_remaining: … ») → le daemon lit 0 ; parser ce format.
- `textureCompression` Standalone/WebGL = 1 sur le `.png.meta` généré : à corriger par `art-import` (édition du `.meta`).

## Run de masse (2026-11-08) — bugs
- `gh.merge` : si la branche était en retard, il rebase puis finit `done` avec `merged: false` sans merger (PR #288). Doit remerger après rebase, ou échouer.
- `art-review` en worktree : aucun `.meta` n'existe (pas d'éditeur), le critère `.meta` part en need-fix → boucle épuisée → GH-252/253 escaladées. Le `.meta` doit être reporté au test (`art-import`).
- Reprise : dispatcher en pause ; GH-252/253 à renvoyer en `to-test` après le correctif (abort du flow escaladé, `POST status {phase:"to-test"}`), le `flow:` de la note doit rester `game-art`.

## Décisions 2026-11-08
- Souris virtuelle PlaytestDriver : abandonnée.
- Bustes (#259-#270) : on continue malgré le 5/10 de #260.
- À faire dans le code : inclure `testCheckout` dans les racines autorisées (aujourd'hui `AIDP_ALLOWED_ROOTS` dans `start-daemon.ps1`).
