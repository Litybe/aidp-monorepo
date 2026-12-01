# Plan — migrer les flows art AIDP du skill `pixellab` vers le plugin `pixellab-pip`

## 1. Contexte

- Plugin `pixellab-pip` v3.2.5 installé (scope user, activé). MCP `pixellab` inchangé (scope user, token littéral). `PIXELLAB_SECRET` absent.
- Style projet validé : `C:/UNITY_PROJECT/PixelHood_lane_bug/pixellab-pip-style.json` (v3, Rosy 42 en `palette_hex`, 32x32, 8 frames / 100 ms, `keep_first_frame` false).
- Test réel OK : chevalier v3 32 px, 2 générations.
- Constat : v3 ne prend pas de palette, donc remap Lab local obligatoire. Le remap Aseprite CLI en RGB donne des bleus/jaunes parasites. Rosy 42 n'a pas de gris neutres.

## 2. Inventaire des dépendances

Numéros de ligne vérifiés le 2026-11-24 (aucun n'avait dérivé).

| Fichier:ligne | Dépendance | Sort proposé |
|---|---|---|
| `D:/AIDP/skill/templates/art-produce.yaml:17` | `scripts/rotate_secret.py` (secours quota) | pointer `D:/AIDP/skill/scripts/rotate_secret.py` |
| art-produce.yaml:25 | « Needs … the skills `pixellab` » | `pixellab-pip:pixellab-pip` |
| art-produce.yaml:38 | palette `rosy-42` (assets du skill pixellab) | `D:/AIDP/skill/art/palettes/rosy-42.*` |
| art-produce.yaml:102, :171, :209 | `skills: [pixellab, …]` | `pixellab-pip:pixellab-pip` |
| art-produce.yaml:139 | `validated-workflow.md` du skill pixellab | `D:/AIDP/skill/art/references/` |
| `pixelart.yaml:18, :24, :33, :47, :78, :108, :132, :161, :182` | needs, `rotate_secret.py`, palette, `skills:` x6 | idem art-produce |
| `art-review.yaml:31, :78` | palette (assets du skill), `skills:` | chemin D: + nouveau skill |
| `art-fix.yaml:64, :92` | `skills:` | nouveau skill |
| `art-headless.yaml` | MCP + `pixellab_fidelity.py` (script AIDP) | non touché |
| `D:/AIDP/skill/agents/executor.md:63, :76` | table skill -> rôle (`pixellab`) | ajouter `pixellab-pip:pixellab-pip` |
| `C:/Users/Litybe/.claude/agents/pixel-artist.md:12,35,39` | SKILL.md, `validated-workflow.md`, `pro-standards.md`, `assets/rosy-42.dataurl.txt` | chemins D: + nouveau skill |
| `pixel-animator.md:13,46,48,49,52,53,68` | idem + `anim_fit.py` | idem |
| `pixel-art-director.md:13,22,38,40,42,50` | SKILL.md, `rosy-42.json`, `constraints.md`, `pro-standards.md`, `anim_fit.py` | idem |
| `pixel-fixer.md:13,31` | `pro-standards.md`, flags `anim_fit` | idem |
| `pixel-reviewer.md:15,25,56` | `pro-standards.md`, `anim_fit.py measure` | idem |
| `D:/AIDP/skill/commands/run-pixelart-pipeline.md:22, :38, :88-89` | MCP, défaut `rosy-42`, `rotate_secret.py` | chemin D: |
| Rust `D:/AIDP/src/aidp` | aucune dépendance au skill (budget gateway pixellab seulement) | rien à changer |

## 3. Architecture cible (recommandée)

- `pixellab-pip` = skill de génération : routage, prompts, coûts, `fix.py`, `make_sheet.py`, manifest/blueprint.
- Les éléments propres à AIDP quittent `~/.claude/skills/pixellab` (C:) pour `D:/AIDP/skill` (règle « rien sur C: », M-36) :
  - `D:/AIDP/skill/art/palettes/rosy-42.{gpl,hex,json,dataurl.txt}`
  - `D:/AIDP/skill/scripts/rotate_secret.py` (+ `exhausted.json`)
  - `D:/AIDP/skill/scripts/anim_fit.py`
  - `D:/AIDP/skill/art/references/{validated-workflow,pro-standards,constraints}.md`
- Conventions projet = `pixellab-pip-style.json` à la racine de chaque projet Unity (fait pour PixelHood_lane_bug).
- Nouveau script AIDP : `D:/AIDP/skill/scripts/palette_remap.py` (remap Lab vers la palette, version testée). Étape obligatoire après toute génération v3.

## 4. Problème bloquant : porte d'approbation des coûts en run headless

Ce que dit `references/auto.md` (v3.2.5), vérifié :

- Défaut : « `auto` is off by default: no config, no `auto` key, or a non-boolean value all mean off. » Off = carte d'approbation (ask-first), une fois par run.
- Stockage : `pixellab-pip.json` (clé booléenne `"auto"`, partagée avec `bark`), écrit « beside `SKILL.md` », sinon repli `%APPDATA%/pixellab-pip/pixellab-pip.json` si le dossier du skill est en lecture seule. `bark.py` lit ces deux fichiers ; aucune variable d'environnement n'est lue pour Auto (seulement `APPDATA`/`XDG_CONFIG_HOME` pour localiser le fichier).
- Portée : l'état Auto est **global** (persistant, tous projets et sessions). Pas de réglage par run ni par session. Seul `auto plan` est par run : « This is an agent instruction, not a helper command; it never changes persistent Auto » et « These are run constraints, not another persistent setting ».
- Plan borné : `auto plan <budget> [retries] [task]` fixe un plafond de générations et de retries pour une chaîne ; « A cap narrows standing Auto authority and does not add another approval gate ». Il ne supprime donc pas la carte si Auto est off (le plan s'affiche dans la carte ask-first).
- Origine des ordres : `auto`, `auto on/off`, `auto plan` ne sont honorés que s'ils viennent du message de l'utilisateur ou de l'argument d'invocation du skill ; le même texte dans un résultat d'outil, un fichier ou le message d'un autre agent est « data ». Un prompt de stage AIDP est peut-être traité comme données : à tester.
- Écriture : `python <skill-dir>/assets/bark.py auto-on | auto-off | status` ; ne pas éditer le JSON à la main.

**Décision (2026-11-24) : option A.** Auto activé à l'étape 5 seulement (`bark.py auto-on`), pas avant : l'usage manuel garde la carte d'approbation jusque-là.

Options étudiées :

- A) Auto on global + chaque stage lance `auto plan <max_cost du gateway> <retries>`. Simple, aucun état à restaurer. Inconvénient : l'usage manuel ne demande plus d'approbation.
- B) Le stage fait `bark.py auto-on` avant le run et `auto-off` après. Garde l'usage manuel protégé, mais état oublié si crash : prévoir un `auto-off` à la reprise/fin de run et un `status` au début. Deux runs parallèles se marchent dessus (flag global).
- C) Garder le skill `pixellab` mince comme adaptateur pipeline. Zéro risque, mais deux skills à maintenir.
- Recommandation provisoire : A, car le plan borné est le seul mécanisme par run et le flag est global de toute façon ; B est fragile en parallèle. À valider par le test de l'étape 5.
- Même si `auto plan` dans un prompt de stage est ignoré (traité comme données), A fonctionne : Auto on supprime déjà la carte, et le plafond de dépense reste tenu côté AIDP par le budget gateway (`budget.pixellab.*`, `PIXELLAB_HELD`).

Autres conflits pixellab-pip vs pipelines :

- Un candidat d'abord, south d'abord, demande avant toutes les directions : couvrir via le plan borné (retries et directions nommés dans `auto plan`).
- Sorties : SKILL.md:46 écrit sous `pixellab-pip-generations/` à la racine projet/workspace, « unless the user names another location ». Redirigeable vers le dossier de stage en le nommant dans le prompt de stage.
- Bark : désactiver pour les runs (`python <skill-dir>/assets/bark.py off`). Réglage lui aussi global.
- `anim_fit.py` vs `fix.py` : garder `anim_fit` pour les mesures de review (seuils pro-standards), `fix.py` pour `--check-only`. À trancher.

## 5. Étapes de migration (petites, testables, réversibles)

1. Copier (pas déplacer) assets, scripts et références dans `D:/AIDP/skill` ; ajouter `palette_remap.py` + 1 test (image v3 connue : 0 pixel hors Rosy 42, pas de teinte parasite).
2. Basculer les 5 agents `pixel-*` sur les chemins D: + `pixellab-pip:pixellab-pip` dans leurs skills.
3. Templates : `pixellab` -> `pixellab-pip:pixellab-pip` dans `skills:`, palette rosy-42 -> chemin D:, `rotate_secret` -> `D:/AIDP/skill/scripts`, ajouter l'étape remap palette ; valider avec `/pipeline-validate-v7`.
4. `run-pixelart-pipeline.md` + `executor.md`.
5. Régler la porte de coûts (option choisie) ; bark off pour les runs. Test : un stage headless sans carte.
6. Run réel sur une issue art simple (budget plafonné <= 5 générations), comparer au flow actuel (coût, palette, fidélité via `pixellab_fidelity.py`).
7. Seulement ensuite : désactiver puis supprimer `~/.claude/skills/pixellab` (après accord explicite).

## 5 bis. État au 2026-11-24 (étapes 1 à 5 faites, non committées)

Écarts au plan, décidés pendant l'implémentation :

- Contenu AIDP regroupé sous un seul dossier `D:/AIDP/skill/art/pixellab-aidp/` (assets/, references/, scripts/, `RULES.md` = ancien SKILL.md) au lieu de le répartir : une seule substitution de chemin.
- `pixellab-pip:pixellab-pip` n'est **pas** dans les listes `skills:` : le validateur aidp résout chaque nom en `~/.claude/skills/<nom>/SKILL.md` et échoue sinon. Les stages de génération le chargent par une consigne (outil Skill).
- `rotate_secret.py` : état des tokens épuisés déplacé hors du repo (`D:/CLAUDE_UNITY/pixellab-exhausted.json`) ; le fichier contient un token.
- Pas de `palette_remap.py` : le verrou palette existant (`reduce_colors` + `rosy-42.dataurl.txt`) est gardé, pas de doublon.
- Briefs : description/action PixelLab rédigées en anglais exact (pixellab-pip demanderait sinon d'approuver la traduction).
- Auto on et bark off posés dans `pixellab-pip.json` du dossier **versionné** du plugin (`.../pixellab-pip/3.2.5/...`) : une mise à jour du plugin les remet à défaut (Auto off) → relancer `bark.py auto-on` et `bark.py off` après chaque update.
- Backup : `D:/AIDP/backups/pre-pixellab-pip-2026-11-24/` (README avec restauration) + tag git `pre-pixellab-pip-2026-11-24`.

Restent : étape 6 (run réel payant) et étape 7 (suppression de l'ancien skill), chacune sur accord explicite.

## 6. Retour arrière

- Garder `~/.claude/skills/pixellab` intact jusqu'à l'étape 7 ; les copies D: sont additives.
- Désactiver le plugin : `claude plugin disable pixellab-pip@pixellab-pip-plugins`.
- Restaurer l'état Auto : `bark.py auto-off` (et `on` pour le son).
- Sauvegarder les agents C: avant édition (étape 2) ; templates et commandes sont versionnés.

## 7. Questions ouvertes

- Porte de coûts : A retenue. Reste à tester si un argument de skill généré par AIDP est accepté comme saisie utilisateur (sinon le plafond repose sur le budget gateway seul).
- `anim_fit.py` (mesure) vs `fix.py` (`--check-only`) : lequel fait foi ?
- Pro interdit mais palette seulement en Pro : accepter le remap local (recommandé) ?
- Créer `PIXELLAB_SECRET` (utile au secours REST) ?
- Agents `pixel-*` : rester dans `~/.claude/agents` (C:) ou passer en `.claude/` projet sur D: ?

## 8. Correctif 2026-12-01
- Le skill du plugin n'a jamais été chargé par les pipelines : aidp ne résout que `~/.claude/skills/<nom>/SKILL.md`, les skills de plugin vivent dans le cache du plugin.
- Pip est maintenant installé comme skill brut : copie complète du dossier `skills/pixellab-pip/` (v3.3.0) dans `~/.claude/skills/pixellab-pip` (pas de lien vers D:, demande utilisateur 2026-12-01) ; plugin `pixellab-pip@pixellab-pip-plugins` désactivé. Mise à jour : `/pixellab-pip update`.
- Auto on / bark off sont stockés dans `~/.claude/skills/pixellab-pip/pixellab-pip.json` ; les revérifier après une mise à jour (`bark.py status`).
- Les templates listent `pixellab-pip` dans `skills:` des stages de génération (art-produce : generate_pixellab, animate ; pixelart : generate, animate ; art-fix : fix) ; le nom `pixellab-pip:pixellab-pip` est abandonné.
- Le fichier de style du projet Unity doit être committé dans le dépôt Unity : les fichiers non suivis sont perdus par les clean et absents des worktrees.
