---
name: github-issue-ticket
description: Use when writing or creating a GitHub issue used as a ticket — feature, bug, technical task, pixel art asset, LDtk map or documentation — that the aidp daemon flows (game-code, game-art, game-map, game-doc) will implement on their own. Produces a precise technical description (files, types, signatures, values) or an art direction, numbered testable acceptance criteria, and test scenarios mapped to each criterion, then creates the issue with `gh`, its aidp routing label and `aidp:ready`. Unity-aware (unity-csharp-dev and unity-shader-hlsl conventions, Editor actions, PlaytestDriver scenarios). Triggers on "crée une issue", "écris un ticket", "nouvelle issue GitHub", "ticket pour", "issue pour implémenter", "/github-issue-ticket".
---

# Issue GitHub = ticket prêt à implémenter

Le lecteur du ticket est un agent sans mémoire de la conversation et sans droit de poser une
question. Tout ce qu'il doit décider seul, il risque de le décider mal. Le ticket doit donc dire
**quoi**, **où** et **comment vérifier** ; il peut laisser le *comment écrire* aux skills de code.

Le ticket est l'entrée du daemon aidp, seul moteur utilisé. Le daemon synchronise les issues, les
route par label et lance le flow : `game-code`, `game-art`, `game-map` ou `game-doc`. Chaque flow
produit une PR en draft, la relit en avocat du diable critère par critère, puis la teste dans Unity
(sauf `game-doc`). Ces agents lisent les titres de section et les identifiants `CA-n` / `T-n` tels
quels : ne les renomme pas.

## 1. Comprendre la demande
1. Reformule la demande en une phrase : qui gagne quoi (joueur, code, outil).
2. Pose les questions qui changent le ticket, **toutes en une fois**, et seulement celles que le
   dépôt ne résout pas : valeurs de gameplay, comportement aux limites, ce qui est hors périmètre.
   Propose une valeur par défaut pour chacune.
3. Choisis la route, elle décide du gabarit :
   - `pixelart` : le livrable est un asset pixel art (sprite, animation de sprite, tileset, icône,
     élément UI dessiné, titre/logo) ;
   - `map` : le livrable est une salle, une région ou un changement du monde LDtk ;
   - `doc` : le livrable est de la documentation (`.claude/BIBLE/`, `Docs/`, ROADMAP) ;
   - `dev` : le livrable est du code ou de la config Unity (C#, scène, prefab, shader, UI câblée).
   Un ticket qui couvre plusieurs routes se découpe : une issue par route (art puis dev, par
   exemple).
4. Une demande trop grosse pour une PR (plus de ~400 lignes, plus de 8 fichiers tests compris, plus
   de 10 `CA`, ou deux fonctionnalités indépendantes) devient plusieurs issues : propose le découpage
   avant d'écrire. Peu de lignes n'excuse pas un dépassement du nombre de fichiers ou de `CA`.
   Découpe par couches livrables seules (logique pure, branchement sur les cas courants, cas
   particuliers) : chaque lot compile, passe ses tests et laisse le jeu dans un état sain sans le
   suivant. Route `pixelart` : un asset principal par issue, dans un plafond de 10 générations
   Pixellab.

## 2. Explorer le dépôt avant d'écrire
Un ticket précis cite le code réel, pas un code imaginé.
1. `rtk gh repo view --json nameWithOwner,defaultBranchRef` ; `.claude/unity-workflow.json` s'il
   existe (`scriptsRoot`, `testsRoot`, `contextDocs`, `branchPrefixes`).
2. Lis les `contextDocs` liés au sujet (game design, specs).
3. Trouve le code touché : types, services, scopes, configs, assets, shaders. Note les chemins
   exacts et les signatures existantes à réutiliser.
4. Projet Unity : range chaque nouveau type selon `unity-csharp-dev` (Models, Configs,
   Repositories, Services, Presenters, Views, Scopes), et chaque shader selon `unity-shader-hlsl`.
   Relève les sondes et commandes de `Assets/Scripts/Playtest/` (`[PlaytestProbe]`,
   `[PlaytestCommand]`).
5. `rtk gh issue list --search "<mots clés>" --state all` : doublon ou issue liée → cite-la.
6. Route `pixelart` : `mcp__aseprite__project_profile` (dossier des sprites, tailles, palette), les
   assets voisins à égaler et les notes de canon (`.claude/BIBLE/` par son index).
7. Route `map` : `Docs/MapDesign/world_graph.json`, le résumé du `.ldtk` (skill `ldtk`), la BIBLE par
   son index (`00_INDEX`, puis les sections de `01_canon` et `06_maps_biomes` concernées).
8. Route `doc` : la BIBLE par son index (`00_INDEX`), les documents à modifier et leur document
   propriétaire.

## 3. Écrire le ticket
Gabarit obligatoire : route `dev`, `references/issue-template.md` (exemple complet :
`references/example-issue.md`) ; route `pixelart`, `references/pixelart-template.md` ; route `map`,
`references/map-template.md` ; route `doc`, `references/doc-template.md`.

Règles d'écriture des routes `pixelart`, `map` et `doc` : voir leur gabarit. Les règles ci-dessous
valent pour la route `dev` ; chiffres, `CA`, `T`, hors périmètre et langue valent pour toutes. Sans
`CA-n`, le daemon classe l'issue en `aidp:triage`.

Règles d'écriture :
- **Chemins exacts.** Chaque fichier est nommé avec son chemin complet et marqué `(nouveau)` ou
  `(modifié)`. Un fichier modifié existe vraiment dans le dépôt.
- **Signatures, pas de code complet.** Interfaces, méthodes publiques, champs de config avec type,
  valeur par défaut et unité (`float jumpHeight = 2.5f // mètres`). Le corps des méthodes revient à
  l'implémenteur.
- **Chiffres.** Toute valeur de gameplay ou de seuil est donnée, avec son unité et l'endroit où
  elle vit (champ de ScriptableObject, propriété de shader). Jamais « rapide », « un peu », « etc. ».
- **Critères d'acceptation** numérotés `CA-1`, `CA-2`… : chacun observable et vérifiable par un
  test. Forme : « Étant donné … quand … alors … ».
- **Scénarios de test** numérotés `T-1`, `T-2`… : chacun dit le type (`EditMode`, `PlayMode`,
  `Playtest`), le nom du test (`Methode_Contexte_Resultat`) ou l'id du scénario (`issue-<n>-ca<k>`),
  les données d'entrée et le résultat attendu chiffré, et les `CA` qu'il couvre. Chaque `CA` est
  couvert par au moins un `T`. Couvre le cas nominal, chaque limite et chaque cas d'erreur.
- **Un scénario par `CA`.** `unity-test` joue un scénario PlaytestDriver par `CA-n` dans l'arène
  `PlaytestArena`, jamais dans un `Level_*`, sans capture ni computer use comme preuve. Chaque `CA`
  doit donc s'affirmer par sonde : `<sonde>.<champ> <op> <valeur>`. Donne l'état posé (`spawn`,
  `teleport`, `give`), les entrées (`hold`, `press`, `wait`) et l'assert.
- **Observabilité.** Une sonde ou une commande absente de `Assets/Scripts/Playtest/` va dans la table
  « Fichiers » et la section « Observabilité » : sans elle, le test échoue (`sonde manquante`).
- **Ressenti.** Un critère que seul un humain peut juger (rythme, sensation) porte le tag
  `needs-feel-check` à la fin de sa ligne. Aucun scénario n'est écrit et le flow s'arrête en
  `blocked: feel-check` : réserve-le à ce qu'aucune sonde ne tranche.
- **Bug.** Le label `bug` lance d'abord un test de reproduction, qui doit échouer sur le code actuel ;
  sinon le flow s'arrête en `blocked: no-repro`. La reproduction doit donc être exacte.
- **Hors périmètre** explicite : ce que l'implémenteur ne doit pas toucher ni « améliorer ».
- **Actions dans l'éditeur** : assigner une référence, créer un asset, poser un composant dans une
  scène. Nomme le chemin de l'asset, le GameObject, le composant et le champ. `unity-review` contrôle
  chaque ligne : une action nécessaire mais absente de la PR est un défaut majeur.
- Langue : celle de `language` dans la conf du projet (français par défaut). Identifiants de code
  en anglais.

## 4. Contrôler avant de créer
Passe la grille `references/ready-checklist.md`. Une case non cochée se corrige avant de montrer le
ticket. Puis montre le ticket complet à l'utilisateur, avec le titre et les labels, et attends son
accord : créer une issue est une écriture sur GitHub, et `aidp:ready` la rend candidate au lancement.

## 5. Créer l'issue
1. Écris le corps dans un fichier temporaire hors du dépôt (heredoc, jamais en argument inline).
2. Titre : `<type>(<zone>): <résumé à l'impératif>`, 70 caractères au plus
   (`feat(player): ajouter le double saut`). Types : `feat`, `fix`, `refactor`, `perf`, `chore`,
   `test`, `docs`. Route `pixelart` : `feat(art): …`, asset principal en premier ; route `map` :
   `feat(map): …` ; route `doc` : `docs: …`.
3. Labels — toujours trois :
   - le **type** (`enhancement`, `bug`…) d'après les labels existants (`rtk gh label list`) ;
   - le **label de routage**, un seul parmi `dev`, `pixelart`, `map`, `doc`. Le daemon prend la
     première règle qui matche, dans cet ordre : art, map, doc, `bug`, code. Un bug de code garde
     donc `bug` et `dev` ;
   - `aidp:ready` : sans lui, l'issue reste en `blocked: not-ready`.
   Si l'un de ces labels n'existe pas dans le dépôt, crée-le sans demander :
   `rtk gh label create dev --color 1d76db --description "Code Unity : route vers le flow game-code"`,
   `rtk gh label create pixelart --color c5def5 --description "Asset pixel art : route vers le flow game-art"`,
   `rtk gh label create map --color 0e8a16 --description "Map LDtk : route vers le flow game-map"`,
   `rtk gh label create doc --color 0075ca --description "Documentation : route vers le flow game-doc"`,
   `rtk gh label create aidp:ready --color 0052cc --description "Prête, candidate au dispatch aidp"`.
   Ne crée aucun autre label sans accord. N'ajoute aucun autre label `aidp:*` : le daemon gère l'état,
   un seul label `aidp:*` à la fois.
4. `rtk gh issue create --repo <owner>/<repo> --title "<titre>" --body-file <fichier> --label <type> --label <dev|pixelart|map|doc> --label aidp:ready`
5. Donne le lien. Il n'y a rien à lancer : le daemon prend l'issue à sa prochaine synchronisation.

Plusieurs issues issues d'un découpage : crée-les dans l'ordre de dépendance, chacune avec
`aidp:ready` dès sa création, y compris les issues dépendantes. Une dépendance s'écrit sur une ligne
seule, la dernière du corps, après « Définition de terminé » : `Dépend de #258, #259.` Rien d'autre
sur cette ligne, et aucune autre ligne `Dépend de` dans le corps (le « Contexte » dit `livré par
#n`). Le daemon la lit et n'attaque l'issue qu'une fois les issues citées fermées : il n'y a pas à
poser `aidp:ready` à la main après chaque merge.

## Lancé par le pipeline `issue-refine`
Le daemon lance ce skill sur une issue en `aidp:triage`. Personne ne répond : aucune question, aucune
validation demandée, les choix ouverts vont dans une section « Hypothèses ». Applique les sections 2
et 3 et le contrôle de la section 4, écris seulement le nouveau corps : l'issue n'est pas créée, et
le pipeline publie le corps et remplace `aidp:triage` par `aidp:ready`. Garde les lignes `Dépend de
#n` / `Blocked by #n` et le corps d'origine sous un bloc `<details>`, comme le demande ce pipeline.
