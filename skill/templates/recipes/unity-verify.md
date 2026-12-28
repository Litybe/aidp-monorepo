# Vérifier un projet Unity depuis un stage aidp (compile gate C1, tests, scénarios C2)

Recette partagée des pipelines `unity-implement`, `unity-review`, `unity-fix` et `unity-test`.
Elle remplace, pour ces pipelines, le `unity-verify.md` batchmode du skill `unity-issue-workflow` :
**l'éditeur Unity reste ouvert pendant toute la file, on ne lance jamais Unity en batchmode** et on
ne ferme jamais l'éditeur.
Seule exception : créer ou modifier un prefab, une scène ou un `.meta` **sur un worktree** (jamais sur
`projectRoot`) avec `python <skill_root>/scripts/unity_batch.py --project <worktree> --method
Game.Cli.Editor.CliCommands.<CreatePrefab|EditScene|BuildScene|Reimport> --arg nom=valeur`. Ce Unity batch
ne touche pas à l'éditeur ouvert (autre dossier, autre `Library`) ; voir l'en-tête du script (durées, prérequis). Le verrou `unity-editor` du daemon garantit qu'un seul stage touche
l'éditeur à la fois (pose-le uniquement si ton stage l'exige ; la revue n'utilise pas Unity).

Chemin de ce fichier : `<skill_root>/templates/recipes/unity-verify.md`
(`skill_root` = `$AIDP_SKILL_ROOT`, par défaut `D:\AIDP\skill`).

Les chemins `.aidp/...` sont relatifs à la **racine du projet Unity** (`context.projectRoot`), jamais
au dossier de stage. `.aidp/` est ignoré par git : ne le commite jamais.

## Lane dev / bug : vérification batch

Les lanes dev et bug ont chacune un projet Unity permanent (worktrees uwt `W:/wt/PixelHood/lane-dev`, `.../lane-bug`, Dev Drive),
utilisé en batchmode, sans éditeur ouvert. `implement`, `repro` et `fix` en mode revue vérifient donc **avant tout
push**, plus jamais en mode différé :

```
python D:/AIDP/skill/scripts/unity_lane.py verify --lane dev|bug --source <checkout ou worktree> [--ref <branche|sha>] [--tests none|EditMode|PlayMode|all] [--filter "Nom.Complet;Autre.Nom"] [--timeout 1800] [--working-tree]
python D:/AIDP/skill/scripts/unity_lane.py baseline --lane dev [--ref origin/main] [--tests EditMode|PlayMode|all]
```

`verify` récupère le commit de `--source` dans le projet de la lane (`git fetch`, `checkout --detach`, `reset --hard`,
`clean -fd`, sans toucher `Library`), compile, lance les tests (défaut `EditMode`) et affiche un JSON :
`{ok, lane, project, ref, sha, compile:{ok, errors:[{file,line,message}]}, tests:{EditMode:{total, passed, failed,
skipped, failures:[{name,message,stack}]}}, seconds, log}`. Code 0 ok, 1 compilation ou test KO, 2 infrastructure
(verrou, Unity ou projet absent, Unity arrêté sans résultat) : le 2 n'est pas un échec du code, rapporte-le tel quel.
Un filtre qui ne retient aucun test sort en 1 avec `error`. `--working-tree` teste les fichiers non commités de `--source`
sans toucher à sa branche : pour essayer un correctif ou jouer un test sans lui, jamais comme preuve finale. Corrige jusqu'à `ok: true`.
`baseline` (lance par l'orchestrateur) écrit `W:/aidp-cache/unity-baseline/PixelHood/latest.json` : `failing` (rouges
deux fois sur main) et `flaky`, pour information. `verify` lit les échecs connus dans `.github/unity-known-failures.txt` du
commit testé, comme la CI : il les marque `known_on_base: true`, les exclut de `ok` et du code de sortie, et donne `new_failed` par mode : seuls les nouveaux échecs sont à corriger.

Le pont de l'éditeur ouvert (sections suivantes) ne sert plus qu'à la lane test.

## 0.0 Mode : quelle vérification selon la lane

- Lanes dev et bug (`game-code`, `game-bug-code`, stages `implement`, `repro`, `fix` avec `fix_from: review`) : le
  code est dans un **worktree**, la vérification passe par `unity_lane.py verify` (section précédente), **avant tout
  push**. Il n'y a plus de mode différé : `verification.compile` et `verification.tests` portent le résultat réel du
  dernier run. Deux codes 2 de suite : `blocked`, `signals.blocked_reason: "unity-lane"`. Un test de reproduction
  (`repro`) est exécuté et vu rouge.
- `--tests PlayMode` et `--tests all` s'emploient **avec `--filter`** (les tests PlayMode que le change ajoute ou
  touche) : la suite PlayMode complète en batch ne termine pas aujourd'hui, elle reste à la lane test.
- Lane test (`game-test-*`, `unity-test`, `unity-fix` avec `fix_from: test`) : checkout principal, éditeur ouvert,
  pont fichier des sections suivantes. Éditeur absent = `blocked: unity-editor`.

## 0. Joindre l'éditeur (pont fichier)

Les sessions headless (`claude -p`) n'ont pas le MCP Unity : le canal officiel est le **pont fichier**
du package `com.aidp.playtest`, ouvert dans l'éditeur (requêtes dans `.aidp/*/requests/`, résultats
dans `.aidp/*/results/`). Le MCP (`mcp__unity-mcp__Unity_*`) n'est jamais une condition : ne le charge
que si ses outils sont déjà là, et n'attends pas sa connexion.

1. `curl -s http://127.0.0.1:3001/api/unity/status` : `editor.running` doit valoir `true` et
   `editor.projectPath` désigner `context.projectRoot` (casse et `/`/`\` ignorés). Si la route ne répond
   pas, regarde le process `Unity.exe` et sa ligne de commande (`-projectpath`).
   La même réponse porte `editor.heartbeat` (copie de `<projectRoot>/.aidp/editor/heartbeat.json`, écrit
   par le package toutes les 2 s) : `state` (`idle`, `compiling`, `importing`, `compile-failed`,
   `entering-play`, `playing`, `paused`, `reloading`, `quitting`), `activeScene`, `dirty`, `playtest`,
   `lastError`, `lastGuard`. **Un `at` plus vieux que `staleAfterSeconds` (15 s) avec un process Unity
   vivant et un état autre que `reloading` = éditeur bloqué** (boîte de dialogue, gel) : sors
   `blocked: unity-editor` tout de suite, en citant l'heure du heartbeat, son `state`, `activeScene` et
   `lastError` dans `summary`, au lieu d'attendre un timeout. Un heartbeat absent (package ancien) ne
   bloque rien : les timeouts ci-dessous s'appliquent.
2. **Éditeur fermé** ou **autre projet** ouvert : arrête-toi. Réponds `status: blocked`,
   `signals.blocked_reason: "unity-editor"`, avec « blocked: unity-editor » et la cause dans `summary`.
   Ne lance pas Unity, pas de batchmode, pas de computer use pour compiler.
3. Le flow `game-*` travaille dans le checkout principal du projet (`context.projectRoot`), là où
   l'éditeur est ouvert : il a déjà basculé ce checkout sur la branche de l'issue (`git.checkout`) et
   tient le verrou `unity-editor` jusqu'au retour sur la base. Vérifie que l'éditeur est ouvert sur
   `projectRoot` (route `unity/status`, §0.1) et que la branche courante est celle de l'issue / de la PR
   (`git branch --show-current`). Sinon `status: blocked`, `signals.blocked_reason: "unity-branch"`,
   « blocked: unity-branch » et les deux branches dans `summary`. **Jamais de `git switch` /
   `git checkout` de branche dans un stage** : la bascule est faite par le flow, pas par toi.

## 0.5 Ce que le pont fait tout seul (garde d'éditeur)

Avant chaque porte (C1, C2, C8), le package met l'éditeur dans un état neutre, sans boîte de dialogue :
les scènes sales sont rechargées depuis le disque (ou sauvegardées, selon `ProjectSettings/AidpPlaytest.asset`),
la scène d'édition `PlaytestArena` est ouverte seule, et `AssetDatabase.Refresh()` importe ce que tu as
écrit pendant que la fenêtre n'avait pas le focus. Conséquences pour toi :

- tu n'as **jamais** à ouvrir, recharger ou sauvegarder une scène, ni à demander un refresh : dépose la
  requête et attends le résultat ; `lastGuard` du heartbeat dit ce qui a été fait ;
- n'écris pas de fichier sous `Assets/` pendant qu'un scénario ou une suite PlayMode tourne
  (`state: playing`) : la préférence *Recompile After Finished Playing* est posée par le package, la
  compilation attend la fin du Play Mode, et ton résultat C2 arriverait avant qu'elle ait eu lieu.
  Écris, puis demande une porte ;
- dans les flows `game-test-*`, le step `unity.refresh` a déjà fait passer une compile gate après le
  `git.checkout` : la première requête C1 du stage est courte, et un éditeur muet y a déjà été signalé.

## 1. Compile gate (contrat C1)

Une compilation = une requête identifiée par un `requestId` unique
(`<stage>-<epoch ms>`, ASCII, sans espace).

1. Dépose `.aidp/compile/requests/<requestId>.json` contenant `{}` : le pont fichier le prend. Écris
   le fichier une seule fois, d'un coup (écris-le sous un nom temporaire puis renomme-le). Le pont peut
   mettre quelques secondes à répondre pendant un domain reload.
2. Attends `.aidp/compile/results/<requestId>.json` : teste sa présence toutes les 5 s, **timeout
   600 s**. Une éventuelle recompilation ne démarre pas tant que le fichier n'existe pas.
3. Lis-le :
   ```json
   { "id": "...", "ok": true, "errors": [ { "file": "Assets/...cs", "line": 12, "column": 5, "message": "CS0103: ..." } ],
     "warnings": 3, "durationMs": 8400, "unityVersion": "6000.6.8f1", "finishedAt": "..." }
   ```
   - `ok: true` : compile gate vert. Les warnings des fichiers que tu as touchés se corrigent aussi.
   - `ok: false` : corrige chaque erreur (`file:line`) et relance une **nouvelle** requête. Au plus
     5 requêtes par stage ; ensuite le stage échoue (`status: failed`) avec la dernière liste.
   - Pas de fichier au bout de 600 s, ou heartbeat périmé avant (§0.1) : lance
     `python <skill>/scripts/unity_lane.py editor-log --path <projectRoot>/Logs/Editor.log` (fenêtre modale, domain reload bloqué, package absent), puis sors
     `blocked: unity-editor` avec le heartbeat dans `summary`.
4. Rapporte dans le JSON du stage : `verification.compile` = `{ ok, errors, warnings, durationMs,
   requestId }`. Ne déclare jamais `ok` pour une compilation qui n'a pas tourné.

Shaders : le gate C1 les couvre si Unity les compile. Pour les erreurs d'import et de shader, lance
`python <skill>/scripts/unity_lane.py editor-log --path <projectRoot>/Logs/Editor.log [--max 20]` : JSON
`{log, bytes, compile|shader|import: {count, items}}`, `items` plafonné à `--max`, `count` = total trouvé.
Ne lis jamais `Editor.log` en entier (plusieurs Mo) : seulement un `Grep` étroit sur ce fichier quand le
résumé ne suffit pas (`count` > `items`, ou contexte d'une ligne).

## 2. Tests EditMode et PlayMode

Après un compile gate vert seulement.

- Lance les tests par l'éditeur ouvert (contrat C8), un `requestId` par mode (`<stage>-<epoch ms>`) :
  dépose `.aidp/test-results/requests/<requestId>-<mode>.json` contenant `{}` (`<mode>` = `EditMode`
  puis `PlayMode`), le pont le prend. N'écris pas à la main d'appel `TestRunnerApi`.
- Attends `.aidp/test-results/<requestId>-<mode>.json` (timeout 300 s EditMode, 600 s PlayMode ;
  teste sa présence toutes les 5 s). Format :
  ```json
  { "id": "...", "mode": "EditMode", "total": 42, "passed": 41, "failed": 1, "skipped": 0, "durationMs": 9000,
    "failures": [ { "name": "Ns.Class.Test", "message": "...", "stack": "..." } ], "finishedAt": "..." }
  ```
  Pas de fichier au délai : `blocked: unity-editor`.
- `total: 0` avec `"note": "no-tests"` (aucune assembly de tests du mode) : `tests: none` (pas un échec, mais dis-le).
- Un test qui échoue est un échec du stage, sauf pour le stage `repro` où le rouge est attendu.
- Pipeline `unity-test`, avec une PR : lance d'abord `<skill_root>/scripts/gha_unity_results.py --repo <owner/name> --pr <n> --out <stage dir>` (attend le check GHA `Tests Unity`, lit l'artefact `unity-tests`). Code 0 : `unity-tests.json` (même forme, plus `source: "gha"` et `run_url`) remplace le compile gate et les suites locales (la CI compile), et le rapport et le commentaire de PR disent « suites issues de GitHub Actions » avec `run_url`. Code 3 (pas de check, délai, artefact absent, `infra_error`) : repli local, ce qui suit.
- Pipeline `unity-test` : les suites ne se lancent pas à la main, `<skill_root>/scripts/unity_tests.py` les lance (C8, requête avec `"filter": [noms complets]` pour un rejeu seul), rejoue chaque test en échec seul deux fois et écrit `unity-tests.json` : `ko` (échoue aux deux rejeux) est seul à trier ; `flaky`, `order_dependent` (échoue dans la suite seulement) et `unverified` (rejeu sans test trouvé) sont des `minor`. Un scénario en échec est rejoué une fois seul. Il passe au second run = `flaky`, un avertissement listé dans le rapport, jamais un échec (pas de bug créé). Il échoue encore = échec, gradé `major` ou `minor` : seul un `major` met `passed` à false et donc crée un bug ; un `minor` est listé dans le rapport sans bug.
- Un nouveau fichier sous `Assets/` a besoin de son `.meta` : l'éditeur ouvert l'a créé, `git status`
  doit le montrer, commite-le avec le fichier. Ne commite jamais `Library/`, `Temp/`, `Logs/`,
  `UserSettings/`, `obj/`, `*.csproj`, `*.sln`, `.aidp/`. Si l'éditeur a réécrit `ProjectSettings/*.asset`
  ou `Packages/packages-lock.json` sans que ton changement l'exige : `git restore` ces fichiers.

## 3. Scénarios PlaytestDriver (contrat C2)

Un scénario par critère `CA-n` de l'issue (et par `T-n` manuel jouable), en données, dans
`Assets/Tests/Playtest/Scenarios/issue-<n>-ca<k>.json` (bibliothèque de non-régression, commitée par
`unity-implement` ou `unity-fix`, jamais par `unity-test`). Une demande ponctuelle va dans
`.aidp/playtest/requests/<id>.json` (même schéma, non commitée).

```json
{ "id": "issue-214-ca2", "timeoutMs": 10000,
  "setup": [ { "cmd": "spawn", "prefab": "Assets/Prefab/Interactable/Shortcut/Levier.prefab", "x": 12, "y": 3, "name": "fixture1" },
             { "cmd": "teleport", "x": 12, "y": 1 }, { "cmd": "give", "ability": "dash" } ],
  "steps": [ { "hold": "rightArrow", "ms": 300 }, { "press": "x" }, { "wait": 400 }, { "capture": "after-dash" } ],
  "assert": [ "player.x > 17.5", { "expr": "player.grounded == true", "withinMs": 500 }, "player.hp == 3", "object.fixture1.exists == true" ] }
```

- **Scène et objets : un scénario ne dépend jamais du contenu d'un niveau.** Sans champ `scene`, le
  scénario joue dans l'arène `Assets/Tests/Playtest/Scenes/PlaytestArena.unity` (GameManager, joueur,
  caméra et sol plat réels, joueur en (0, 0.54), sol de x -40 à 400) : **n'écris pas `scene`**, ou écris
  exactement ce chemin. Aucun `Level_*` dans `scene`, et ne modifie jamais un `Level_*` (ni une scène,
  ni un prefab) pour un test.
- Les objets de test (levier, ennemi, objet à ramasser, plateforme...) se posent avec la commande
  générique `spawn` dans `setup` : `{ "cmd": "spawn", "prefab": "Assets/.../X.prefab", "x": 12, "y": 3,
  "name": "fixture1", "active": true }` (`name` optionnel, défaut = nom du prefab ; `z` et `active`
  optionnels). Les objets posés sont détruits à la fin du scénario. Se place par rapport à l'arène :
  `teleport` le joueur près de l'objet, ne compte pas sur une position de niveau.
- Sonde générique `object` : `object.<name>.x`, `.y`, `.active`, `.exists` (`object.fixture1.exists == true`,
  `object.fixture1.x ~= 12 ± 0.1`) ; `exists` vaut faux, sans erreur, quand l'objet n'existe plus.
- Un prefab qui manque (`spawn: no prefab at ...`) est une erreur du scénario : corrige le chemin, ne
  remplace pas par un `Level_*`. Une scène d'arène absente est un point à signaler (le jeu la génère par
  `-executeMethod Game.Playtest.EditorTools.PlaytestArenaBuilder.Build`).

- Steps : `hold` (touche + `ms`), `press`, `release`, `tap`, `wait` (ms), `capture` (nom). Touches =
  noms de `UnityEngine.InputSystem.Key` en camelCase ; manette `gamepad.<control>` en option.
- Asserts : `<sonde>.<champ> <op> <valeur>`, op `== != < <= > >=`, `~=` avec tolérance
  (`player.x ~= 17.5 ± 0.2`) ; forme objet avec `withinMs` (vrai au moins une fois dans le délai).
- Sondes (`[PlaytestProbe("player")]`) et commandes (`[PlaytestCommand("teleport")]`) : celles du jeu
  vivent dans `Assets/Scripts/Playtest/`. Une sonde ou une commande qui manque pour un critère est un
  point à implémenter (stage `implement` ou `fix`), pas à contourner par un test faux.

Lancer un scénario :
1. Dépose le scénario dans `.aidp/playtest/requests/<id>.json` (copie du fichier de
   `Assets/Tests/Playtest/Scenarios/` pour un scénario de la bibliothèque) : le pont (FileSystemWatcher)
   l'exécute et gère l'entrée et la sortie de Play Mode.
2. Attends `.aidp/playtest/results/<id>.json` (timeout = `timeoutMs` du scénario + 60 s ; pas de
   polling plus serré que 3 s).
3. Lis-le :
   ```json
   { "id": "...", "passed": false, "durationMs": 4200,
     "asserts": [ { "expr": "player.x > 17.5", "passed": false, "actual": 16.9, "message": "..." } ],
     "captures": [ ".aidp/playtest/results/<id>/after-dash.png" ], "gif": null, "log": [], "error": null }
   ```
   `passed: false` ou `error` non nul = scénario KO ; garde `expr`, `actual`, `message` comme preuve.
   Les captures sont réduites à 1024 px de large par défaut (ratio gardé, jamais agrandies). Pour un
   contrôle de détail (texte, sprite), mets `"captureMaxWidth": 0` (taille native) ou une largeur en px dans
   le scénario.
   `gif: null` est normal quand `D:\DevTools\ffmpeg\bin\ffmpeg.exe` n'existe pas.
4. Le résultat ne vient jamais d'une capture d'écran ni du computer use : seulement du fichier de
   résultat. Pas de fichier au délai : `blocked: unity-editor`.

Preuves : mets dans le commentaire de PR le tableau scénario / critère / résultat / valeurs, et les
captures utiles (copie-les sous `Docs/` ou joins-les selon `references/github.md` du skill
`unity-issue-workflow` ; sans cela, cite leur chemin `.aidp/...`).

## 4. Critère `needs-feel-check`

Un critère de « feeling » (rythme, sensation, lisibilité visuelle) que seule une session humaine peut
juger porte `needs-feel-check` dans l'issue. Aucune sonde ne le tranche : ne l'invente pas. Les autres
critères se testent normalement ; le stage conclut `blocked` avec `signals.blocked_reason:
"feel-check"` et la liste de ces critères (un check manuel dans une session Desktop).

## 5. Sorties de statut, rappel

| Situation | Réponse du stage |
|---|---|
| `unity_lane.py verify` en code 2 deux fois de suite, stage `implement` / `repro` / `fix` de revue | `blocked`, `signals.blocked_reason: "unity-lane"` (jamais « deferred ») |
| Éditeur fermé ou sur un autre projet, stage `unity-test` ; ou pas de résultat C1 / C2 / C8 au délai éditeur ouvert | `blocked`, `signals.blocked_reason: "unity-editor"` |
| Branche courante du checkout différente de celle de l'issue | `blocked`, `signals.blocked_reason: "unity-branch"` |
| Critère `needs-feel-check` à juger | `blocked`, `signals.blocked_reason: "feel-check"` |
| Erreurs de compilation que tu ne sais pas corriger en 5 requêtes | `failed`, liste `file:line` |
| Scénario ou test KO | pas un blocage : `completed` avec `passed: false` (pipelines `unity-test`) |
