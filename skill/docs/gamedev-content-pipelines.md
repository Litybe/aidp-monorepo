# Pipelines de contenu gamedev : art, map, audio, doc

Templates `version: 5` (famille `-goal` active ; les `*-lite-*` et les anciens multi-stages sont archivés dans `templates/legacy/`, ignorés par la découverte. Les corps des sections ci-dessous décrivent les `*-lite-*` archivés, dont les `-goal` sont les successeurs : mêmes entrées et sorties lues par les flows, mêmes limites ; la façon de travailler est laissée à l'agent, lire le YAML `-goal`), joués par `aidp` et appelés par les flows `game-art-goal`, `game-map-goal`, `game-audio-goal`, `game-doc-goal` et leurs flows de test (`game-test-art-goal`, `game-test-map-goal`). Les pipelines `unity-*-lite-*` et `issue-refine` (archivés) sont décrits ailleurs ; le contrat du compile gate C1 et des scénarios C2 est dans `unity-verify.md` (skill `unity-issue-workflow`).

| Route | Produire | Revue | Test et correction |
|---|---|---|---|
| `art` | `art-produce-goal` | dans la production | `art-test-goal` |
| `map` | `map-produce-goal` | dans la production | `map-test-goal` |
| `audio` | `audio-produce-goal` | dans la production | aucun |
| `doc` | `doc-write-goal` | dans la production | aucun (pas d'éditeur Unity) |

## Sorties lues par les flows (contrats C4 et C9)

Le dernier stage de chaque pipeline écrit `result.json` (objet plat, champs C4) et recopie ces
valeurs dans les `signals` de son enveloppe. Le daemon expose chaque clé de `result.json` comme
`steps.<id>.outputs.<clé>`, en plus des fichiers déjà exposés (`pr.json`, `verdict.json`,
`findings.json`, `review.md`, `report.md`). Statut `blocked` : raison dans `signals.blocked_reason`.

| Pipeline | Stage | `result.json` (champs) |
|---|---|---|
| `art-produce-goal`, `map-produce-goal`, `audio-produce-goal`, `doc-write-goal` | `executor` | `pr` (numéro), `branch`, `summary`, `verdict` (`clean`, `fixed` ou `blocked`), `pushed` |
| `art-test-goal`, `map-test-goal` | `executor` | `passed` (booléen), `pushed`, `verdict` (`passed`, `fixed`, `failed` ou `blocked`), `summary`, `report` (+ `pr`, `fixed`, `failed`, `blocked`) |

Fichiers conservés : `pr.json` (`pr`, `branch`, `summary`, `url`, …), `verdict.json` (`fix_needed`,
`blocking`, `next`, …), `findings.json` (`findings`, `fix_needed`, `criteria`), `review.md`
(« ## Revue avocat du diable — verdict : done \| need-fix »), `report.md`. Collision de clé :
`steps.<id>.outputs.pr` est le numéro de `result.json`, le fichier `pr.json` passe sous `pr_file`.

Ids de stage (C5) : `prepare`, `brief`, `generate`, `generate_reference`, `generate_pixellab`, `animate`, `fix`, `import`, `test`, `graph`,
`rooms`, `write`, `review`, `verdict`, `report`. La politique de modèles du daemon (T5) remplace
le modèle écrit dans le template ; les valeurs écrites sont les défauts.

## art-produce-goal (legacy : templates/legacy/art-produce.yaml)

Paliers de modele : `low` (type Haiku), `medium` (Sonnet), `high` (Opus), `fabulous` (Fable). Dans cette section, haiku/sonnet/opus se lisent low/medium/high ; chaque provider les mappe sur ses propres modeles dans `~/.aidp/config.json` `providers.<id>.models` (editable dans les reglages Studio/Desk).

Issu de `pixelart` (conservé). `prepare` (haiku : issue, branche `art/<n>-<slug>`) →
`brief` (sonnet, `pixel-art-director`) → `generate_reference` (opus, `executor`, MCP Aseprite seul :
référence dessinée à la main) → `generate_pixellab` (sonnet, `pixel-artist`, Pixellab depuis cette référence) → `animate`
(opus, `pixel-animator`, passe-plat pour un asset statique) → `verify` (sonnet, `pixel-reviewer`) →
boucle `correction` (`fix` sonnet `pixel-fixer` + `recheck` sonnet, 2 tours) → `report` (haiku :
commit, push, PR draft `Closes #n`).

- Entrées : `issue`, `prompt`, `asset_kind`, `source`, `style_ref`, `view`, `size`, `palette`
  (`rosy-42`), `max_cost` (défaut **10** générations par issue), `feature`.
- Rendu final : c'est toujours celui de Pixellab, même si l'issue prescrit une grille ou un dessin à la main. Aseprite sert à la référence et aux retouches mineures ; `scripts/pixellab_fidelity.py` échoue si `fix` s'en écarte trop.
- Budget Pixellab (C6) : `brief`, `generate_pixellab`, `animate` et `fix` écrivent `pixellab-usage.json`
  (`balanceBefore`, `balanceAfter`, `generations`, `jobs`, `recordedAt`) ; le plafond de 10
  générations, tous stages confondus, est rappelé dans leur policy. Le stage `report` additionne
  les usages dans le corps de PR. Le daemon agrège et applique la réserve ; il n'appelle jamais
  Pixellab.
- Sorties : `pr.json`, `result.json`. La boucle lit `stages.verify.outputs.findings.fix_needed`.

## Ancienne revue art (templates/legacy/art-review.yaml, art-fix.yaml)

Avocat du diable art, lecture seule. `prepare` (haiku : PR, critères, téléchargement des fichiers de
la PR dans le dossier de stage) → `review` (sonnet, `pixel-reviewer` : `sprite_inspect`, `tag_list`,
`lint` avec la palette, `anim_audit` par tag, `unity_validate`, `.meta` lu en texte : 16 PPU, Point,
sans mipmap, compression none, conformité au brief et à la palette, défauts IA) → `verdict` (haiku).
Entrées : `issue`, `pr`, `palette`. Sorties : `findings.json`, `review.md`, `verdict.json`, `result.json`.

## art-test-goal (legacy : templates/legacy/art-import.yaml)

Un seul stage `executor`, sans éditeur Unity : il lit la CI, contrôle, corrige ce qui bloque et relance les contrôles et
les tests KO (trois tentatives par défaut constaté), puis rend `passed`. Il ne pousse rien si un défaut reste. Il n'assouplit aucun critère. Avant :

Test Unity d'un asset. `prepare` (haiku) → `import` (sonnet : compile gate C1, `.meta` vérifiés et
corrigés par le MCP Unity si l'importeur ne les applique pas, sprite placé dans une scène de test
`Assets/Tests/Playtest/ArtImport.unity`, animation jouée au moins deux boucles, captures,
console propre) → `report` (haiku). Entrées : `issue`, `pr`, `scene`. Sorties : `import.json`,
`result.json`, `report.md`. Éditeur absent ou MCP muet : `blocked: unity-mcp`. Le verrou
`unity-editor` (C3) est porté par l'étape du flow, pas par le template.

## map-produce-goal (legacy : templates/legacy/map-produce.yaml)

Suit `map-create`. `prepare` (haiku : issue, BIBLE par index, état de départ, branche
`map/<n>-<slug>`) → `graph` (opus, `map-world-design` : `world_graph.json` étendu,
`validate_graph.py` à zéro FAIL avant toute géométrie) → `rooms` (opus, `map-room-design` puis
`ldtk` : un brief par salle, blockout, gameplay, détail, rendu PNG et `room_metrics.py` à chaque
passe, 3 itérations par salle) → `report` (haiku : `room_metrics.py --all --graph`,
`validate_graph.py --ldtk`, `ldtk validate`, rendus monde et salles, commit, push, PR draft). Un
FAIL restant bloque la livraison. Le `.ldtk` n'est modifié que par le CLI du skill `ldtk`. La PR
liste « À câbler dans Unity » (règles U1 à U6 de `unity-import.md`) et rappelle de rouvrir LDtk et de
sauver (Ctrl+S). Entrées : `issue`, `prompt`, `ldtk_file`, `graph_file`. Sorties : `graph.json`,
`rooms.json`, `metrics.txt`, `pr.json`, `result.json`.

## Contrôle des variantes `map-*-goal` : `scripts/map_gate.py`

`map-produce-goal` et `map-test-goal` partagent un même verdict :
`validate_graph.py` et `room_metrics.py --all --graph` sont comparés entre la base de la PR et la branche,
et seul un FAIL ajouté bloque ; une erreur de `ldtk.py validate` sur la branche bloque toujours. Un FAIL qu'un ticket ne peut pas fermer (lot partiel)
se déclare dans le corps de l'issue, une ligne par FAIL, code puis salle ou région :

```markdown
## FAIL attendus
- `R-MONDE-06` `region R2` : fermé par #12.
```

## Ancienne revue map (templates/legacy/map-review.yaml, map-fix.yaml)

Trois axes calculés par script, pas déclarés : solvabilité (`validate_graph.py --ldtk`, pas de
softlock, verrous vus avant leur clé), sauts calibrés sur le mouvement du joueur (`room_metrics.py`,
`r1lint.py`, constantes de `map-create/references/constants.md` : saut 6,7 cellules, portée 11,4,
13,2 avec le coyote, double saut 13,3, dash 8, saut mural 9,6 ; ouvertures de porte de 4 à 8
cellules), cohérence BIBLE (règle `04_regle_de_conflit`). Puis les critères de l'issue. Sorties :
`findings.json`, `review.md`, `verdict.json`.

## map-test-goal (legacy : templates/legacy/map-test.yaml)

Un seul stage `executor`, sans éditeur Unity : il lit la CI, contrôle, corrige ce qui bloque et relance les contrôles et
les tests KO (trois tentatives par défaut constaté), puis rend `passed`. Il ne pousse rien si un défaut reste. Il n'assouplit aucun critère. Avant :

`prepare` (haiku : salles touchées, chemins critiques calculés depuis `world_graph.json` en
respectant `requiert`, sondes et commandes du jeu) → `import` (sonnet : compile gate C1, réimport du
`.ldtk`, salles présentes dans la scène, console) → `test` (sonnet : un scénario C2 par chemin
critique dans `Assets/Tests/Playtest/Scenarios/issue-<n>-ca<k>.json`, joué par
`PlaytestBridge.Run`, résultats `.aidp/playtest/results/`) → `report` (haiku : `result.json`,
commit et push des seuls fichiers de scénario). Une sonde ou commande absente du jeu est « non
testable » et fait échouer `passed` si elle couvre un critère. Entrées : `issue`, `pr`, `scene`,
`ldtk_file`, `graph_file`.

## doc-write-goal (doc-review-fix-lite-helium archivé ; legacy : templates/legacy/doc-*.yaml)

`doc-write` : `prepare` (haiku : plan de lecture par `00_INDEX`) → `write` (sonnet : édition de
`.claude/BIBLE/`, `Docs/`, ROADMAP ; `01_canon` gagne, puis le document propriétaire ; une
contradiction est notée dans `99_revue_critique/`, jamais effacée ; section « Questions ouvertes »
conservée) → `report` (haiku : commit, push, PR draft). `doc-review` : `prepare` → `review` (sonnet :
canon, conventions d'identifiants et marquages d'état, chiffres, structure, liens, critères) →
`verdict`. Pas de test Unity.

## Correction lite archivée (*-review-fix-lite-*) et legacy (templates/legacy/*-fix.yaml)

Correction d'une PR après une revue `need-fix` (ou un test KO). `prepare` (haiku : PR, branche,
constats ❌/⚠️ de la dernière revue et fils non résolus, tour de correction, rapport du tour précédent) → `plan` (opus, lecture seule) → `fix` (sonnet) : commit
sur la branche de la PR, push sans force, réponse sur chaque fil, un commentaire `<route>-fix-summary`.
Aucun Unity ; la PR reste en draft (`ready` et fusion = le flow). Jamais d'assouplissement d'un critère.

- Entrées : `issue`, `pr`, `feature` ; `fix_from: review|test` (défaut `review`) pour `art-fix` et
  `map-fix` (`test` = échecs du dernier rapport `art-import` / `map-test`). `doc-fix` : revue seule.
- `art-fix` (agent `pixel-fixer`) : corrige à la main dans Aseprite, re-mesure (`lint`, `anim_audit`,
  `unity_validate`), exporte pour Unity ; Pixellab limité aux appels gratuits et aux nettoyages à
  0,1 génération dans le plafond de 10 ; `pixellab-usage.json` (C6) si Pixellab est appelé.
- `map-fix` : graphe par `map-world-design` (`validate_graph.py` à zéro FAIL), salles par
  `map-room-design` et le CLI `ldtk` (`room_metrics.py`, rendus PNG) ; un FAIL restant bloque le push.
- `doc-fix` : alignement sur `01_canon` puis le document propriétaire, contradiction notée dans
  `99_revue_critique/`, coherence checks de `doc-write`.
- Sortie : `result.json` `{pr, branch, summary, pushed}` ; `fix.json` porte le détail. Aucun constat
  ouvert : `pushed: false`, rien posté.

### Étape `plan` (`templates/legacy/art-fix.yaml`, `map-fix.yaml`, `doc-fix.yaml`, `unity-fix.yaml`)

Entre `prepare` et `fix`, `plan` (opus, agent `planner`, `stage_dir_only`, lecture seule : aucune édition,
aucun git qui écrit, aucune écriture GitHub) produit `plan.md` et `fix-plan.json`
`{steps: [{finding_ids, files, change, verification}], risks, out_of_scope}`. Entrées : constats de la
revue, diff de la PR, issue et critères, mémoire C10 (`--stage plan`) et, dès le 2e tour,
`context.previous_fix` (dernier commentaire `<route>-fix-summary` et ses lignes ⏸️). Chaque constat
bloquant ou majeur a au moins une étape (fichier exact, symbole ou asset, changement précis, vérification) ;
un constat à ne pas corriger (faux positif, hors périmètre) est dans `out_of_scope` avec sa raison. Au
2e tour le plan explique pourquoi le tour précédent a échoué et change d'approche. Sans constat ouvert,
plan vide. `art-fix` : le plan ne prévoit que des retouches mineures du rendu Pixellab ; un besoin de
redessin va dans `out_of_scope`.

`fix` reçoit le plan (`needs: [prepare, plan]`), le suit étape par étape, sans élargir le périmètre, et
rend compte de chaque étape dans `fix.json` `plan_steps: [{index, finding_ids, status done|skipped, reason}]`.
Contrats de sortie (`result.json`, signaux) inchangés.

## Flows : qui appelle quoi

Deux voies (contrat C13). **Voie de dev**, en parallèle : `game-full-goal`, `game-art-goal`, `game-map-goal` tournent en
**worktree** (`workspace` par défaut), sans éditeur Unity. Claim (`aidp:in-progress`) → `git.worktree` →
`git.branch` → produire (`pushes: true`, branche et PR draft poussées), revue par un sous-agent et corrections dans la même session, sans étape de revue dans le flow) →
**stop** : `ticket.to_test` (label `aidp:to-test` et phase `to-test` du ticket) → `worktree.remove`, le flow
finit `done`. Les stages de dev ne lancent ni compile gate C1 ni tests C8 (`verification.compile =
"deferred"`, `unity-verify.md` §0.0).

**Voie de test**, une issue à la fois par projet : le dispatcher lance le `test_flow` de la route
(`routing.yaml`) quand la voie est libre (`dispatcher.test_slots`, 1). `game-test-code-goal`, `game-test-art-goal` et `game-test-map-goal` tournent en worktree (les deux derniers sans éditeur). Dans `workspace: project`, `git.checkout` (`checkout`) exige un checkout propre, sinon `blocked: dirty-checkout`. Ensuite (`aidp:testing`), trois passes et deux corrections au maximum : le flow lance la CI complète et attend les checks de la PR, l'agent lit les résultats, corrige, relance seulement les tests KO et pousse. L'agent tourne toujours en passe 1, en passe 2 seulement si c'est rouge, jamais en passe 3 ; il ne lance jamais la CI complète. Pour la map et l'art, il peut corriger un test seulement si celui-ci contredit un critère écrit de l'issue, jamais le code du jeu. Puis `gh.pr_ready`
→ `aidp:awaiting-merge` → `merge_approval` humain → `gh.merge` → `aidp:done`.

**Verrou** : un run `workspace: project` tient la ressource `unity-editor:<projet>` de sa première
étape (`git.checkout`) jusqu'au retour (`git.restore`, ou fin du run). Un second flow de test reste en
`waiting_external` (`resource:unity-editor`) sur son `git.checkout`. Les étapes n'ont pas de clé
`resource:` ; les stages ne changent jamais de branche. `game-doc-goal` reste en worktree jusqu'au merge (pas d'Unity).

| Voie de dev | Produire | Revue / correction | Fin | Voie de test (`test_flow`) | Test ⇄ correction |
|---|---|---|---|---|---|
| `game-full-goal` | `unity-implement-goal` | dans `unity-implement-goal` | `to-test` | `game-test-code-goal` | `unity-test-and-fix-goal` |
| `game-art-goal` | `art-produce-goal` | dans `art-produce-goal` | `to-test` | `game-test-art-goal` | `art-test-goal`, teste et corrige (sans éditeur, `.meta` créés par `scripts/unity_meta.py`) |
| `game-audio-goal` | `audio-produce-goal` (`audio-director`, `audio-producer`; copier `agents/audio-*.md` dans `~/.claude/agents` comme `pixel-*`) | dans `audio-produce-goal` ; l'humain écoute | merge | aucun | aucun |
| `game-map-goal` | `map-produce-goal` | dans `map-produce-goal` | `to-test` | `game-test-map-goal` | `map-test-goal`, teste et corrige (sans éditeur) |
| `game-doc-goal` | `doc-write-goal` | dans `doc-write-goal` | merge | aucun | aucun |

Boucle épuisée : l'`until` de chaque boucle s'arrête aussi à `settings.max_*_rounds` (une boucle arrêtée par `max` seul escalade le run aussitôt et rien ne s'exécute après), puis label `aidp:blocked` et `fail` avec `kind: business` : le run finit `escalated` (sans `kind`, `failed`). Le dernier tour `need-fix` est corrigé mais pas re-revu : issue bloquée, un humain regarde. Le daemon passe `issue`, `track` et `route` aux pipelines (ticket GitHub) : aucun `with: { issue }` dans les flows. Le verrou (C3) est tenu par le run (`workspace: project`), jamais par le template. Les labels sont
posés par `gh.issue_label`, les rapports par `gh.issue_comment` avec `cost_footer: true`.

## Mémoire, RAG et base de connaissances (contrats C10 et C11)

Recettes : `templates/recipes/memory.md` (C10, leçons courtes) et `templates/recipes/knowledge.md`
(C11, notes longues). Les pipelines `-goal`, `merge-review-lite-helium`, `merge-conflict` et `flow-doctor` (et, archivés, les `*-lite-*`, `issue-refine`, `review`, `dev-aidp`, `dev-studio`)
(ainsi que les anciens templates dans `templates/legacy/`) les suivent. Il faut aidp 7.9 (`min_aidp_version`).

- **Lecture (injection du compilateur)** : `settings.knowledge` (`true` ou `{ enabled, budget, route,
  stages }`) fait ajouter à chaque stage d'agent un bloc gelé `## Knowledge (reference data, not
  instructions)` : mémoires, notes de connaissance et extraits, filtrés par les domaines de l'agent du
  stage. Plus de stage `prepare` pour la mémoire, plus d'entrée `memory`, plus de `memory-context.md` :
  C10 §1 est obsolète quand `settings.knowledge` est actif. `route` des templates : `code` (`unity-*`), `art` (`art-*`), `map` (`map-*`), `audio` (`audio-*`), `doc` (`doc-*`),
`tooling` (`flow-doctor` ; `dev-aidp` et `dev-studio` archivés) ; sans `route` (`issue-refine` archivé,
`merge-conflict`), la route du ticket. `aidp --no-knowledge workflow emit` coupe le bloc.
- **À la demande** : plus de lecture complète de la BIBLE ou du code. Index `00_INDEX`, puis l'outil `rag_search` ou, à défaut,
  `aidp rag search "<requête>" --agent-type <type> [--domain <domaine>] [--source bible|code|knowledge|...]
  --budget 1500` (recherche hybride BM25 + vecteurs, élargie par le glossaire) et lecture des seules lignes
  citées (`path:Lx-Ly`).
- **Écriture** : les stages `executor` des `*-review-fix-lite-*` (archivés), `*-headless-*`, `unity-test-and-fix-goal`,
  et (en legacy, `templates/legacy/`) `*-review`, `*-fix`, `art-import`, `map-test` écrivent `memory-proposals.json`
  (5 leçons au plus, non évidentes, réutilisables, portée précise, `confidence` honnête ; liste vide
  admise). Le daemon l'ingère à la fin du run ; l'approbation reste humaine (CLI ou front) sauf
  `evidence` >= 2 et `confidence` >= 0,8.
- **Notes de connaissance** : les mêmes stages écrivent aussi `knowledge-proposals.json` (5 au plus :
  `action` add|update|supersede, `domain`, `scope` global|project, `slug`, `title`, `body` en sections
  `##` de 8000 caractères au plus, `tags`, `agents`, `importance`, `target` pour update et supersede,
  `evidence`), et les stages de production (`unity-implement-goal`, `art-produce-goal`, `map-produce-goal`, `audio-produce-goal`, `doc-write-goal`)
  seulement si le run a établi quelque chose de nouveau (sinon liste vide). À proposer : un patron
  Unity/C# adopté, une règle de pixel art ou d'animation validée en revue, une règle de level design ou
  de salle, une décision de mécanique, un piège d'outil. À ne pas proposer : ce que le code ou git
  montrent, un correctif ponctuel, une leçon courte (c'est une mémoire). Le daemon réconcilie à la fin du
  run (dédoublonnage par similarité) ; `lore`, `game-design` et `rooms` vont toujours dans la boîte de
  revue `Knowledge/_inbox` : `aidp memory inbox list`, puis `approve <nom>` ou `reject <nom>` (`aidp memory ingest-knowledge <fichier|dossier>` ingère un fichier de propositions à la main).
- **Où vivent les notes** : `<vault>/Knowledge/_global/<domaine>/<slug>.md` (valables pour tout jeu :
  patrons Unity/C#, règles de pixel art) et `<vault>/Knowledge/<repo>/notes/<domaine>/<slug>.md` (un jeu :
  mécaniques, salles, lore). Domaines : `game-design`, `lore`, `mechanics`, `rooms`, `unity`, `csharp`,
  `pixel-art`, `pixel-animation`, `level-design`, `tooling`. Frontmatter `type: note`, `domain`, `tags`,
  `agents`, `status` (active|proposed|superseded), `importance`. `Knowledge/_glossary.md` (bloc `yaml`
  `groups:`) liste les synonymes français et anglais utilisés pour élargir les requêtes.
- **Modèle d'embedding** (recherche vectorielle, une fois, à la main) : `git clone
  https://huggingface.co/minishlab/potion-multilingual-128M
  <AIDP_GATEWAY_DIR>/memory/models/potion-multilingual-128M` (`git lfs` requis). Sans lui, BM25 seul ;
  `aidp memory model status` dit où en est l'installation.
- **Agents hors pipeline** : le hook `SubagentStart` (`aidp memory hook subagent-start`, dans
  `hooks/settings.example.json`) injecte les notes de l'agent lancé.
- **Échec** : bloc absent ou commande en erreur, le run continue sans et le rapport le signale.
  Jamais de `blocked` pour cela.
- **Dépend du binaire** : aidp 7.8 pour `settings.knowledge`, `knowledge-proposals.json` et le hook ; sur
  un binaire plus ancien le champ est ignoré et les stages travaillent sans bloc.
- **Cohabitation avec `knowledge-read` / `knowledge-update`** (fragments archivés, utilisés par
  `dev-aidp`, `dev-studio`, `knowledge-init`, tous archivés) : la base de connaissance (`<vault>/Knowledge/<repo>/`) garde
  des notes longues par feature (règles, flux, carte du code) ; la mémoire garde des leçons courtes
  (600 caractères) et ciblées par route et chemin. Les deux ne se remplacent pas : `knowledge-read`
  résume une feature avant une découverte, `memory context` rappelle des pièges et décisions précis. Le
  corpus RAG indexe aussi ces notes (source `knowledge`) : `rag search --source knowledge` les retrouve sans
  les relire en entier. Ne recopie pas une note de connaissance en mémoire.

## Écarts connus

- `resource: unity-editor` (C3) n'est pas un champ de stage : le flow de test `game-test-code-lite-sonnet` (archivé) le tenait pour tout le run (`workspace: project`) ; les `-goal` travaillent en worktree.

## Bugs levés par un test en échec

Les flows `game-test-code-goal`, `game-test-art-goal`, `game-test-map-goal` confient test et correction à un seul agent (`unity-test-and-fix-goal`, `art-test-goal`, `map-test-goal`), relancé une seule fois si la CI ou les checks de la PR sont encore rouges, avant de bloquer. L'ancien modèle à création d'issue bug (`bug-write`, archivé dans `templates/legacy/bug-write.yaml`, flows `game-bug-*-lite*` archivés) : branche `fix/GH-<bug>` depuis `feat/GH-<n>`, PR vers `feat/GH-<n>`, merge auto si `clean`/`fixed`. Patch `routing.yaml` : voir `templates/flows/README.md`.
