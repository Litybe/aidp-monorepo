# Rétrospective d'apprentissage — GH-942 / game-test-code-lite-sonnet

- Ticket : GH-942 — sons de télégraphe du Grand-duc
- Flow : `game-test-code-lite-sonnet`
- Statut final : `escalated`, étape `review_failed_escalate`, détail `escalated`
- Fin de run : 2026-12-10
- Portée : lecture des artefacts Vault uniquement. Aucune modification de dépôt (W:/PixelHood, W:/wt, D:/AIDP/src), de ticket, de flow ou de mémoire AIDP.

## Chronologie utile

1. `124056-d9e0` — merge-review de #943 sur `3520faa` : `need-fix` avec 4 constats —
   M-1 aucune revue de lane `unity-review` (`reviews=[]`), M-2/M-3 `.meta` manquants sur
   `issue-942-ca1.json` / `issue-942-ca2.json`, M-4 check CI `Unity .meta` rouge et PR en Draft.
2. Commit `chore(meta): add Unity meta files` et PR sortie du Draft : les constats M-2/M-3/M-4
   sont clos, l'issue reste couverte par les tests (CA-1/CA-2/CA-3 verts, CI verte).
3. `170309-dcb8` puis `185615-5918` — merge-review sur `d964dcc3` : seul M-1 subsiste
   (aucune revue de lane `unity-review` done, `reviews=[]`), alors que les scénarios passent,
   la CI est verte, la PR est prête et il n'y a aucun thread non résolu.
4. `182321-20d4` et `210713-8360` — `unity-review-fix-lite-sonnet` en mode `merge-review` :
   réponse `blocked`, 1 finding ouvert, « la publication d'une revue de lane est interdite en
   mode merge-review », aucun commit ni push.
5. Boucle épuisée (`max_fix_rounds`) → `review_failed_escalate`.

## Cause racine

Le seul constat bloquant final est procédural : la merge-review exige une revue de lane
`unity-review` avec verdict `done` sur le commit de tête. Le template
`unity-review-fix-lite-sonnet` v5 dit explicitement qu'un constat `evidence` de revue de lane
manquante est clos en la publiant (verdict `fixed`, `pushed: false`), et que `blocked` est
interdit dans ce cas. Le stage a répondu `blocked` en contraignant sa propre consigne.

La flow `game-test-code-lite-sonnet` n'a pas d'étape `unity-review` : la merge-review est la
seule qui évalue le head, et son fixer refuse de publier la preuve. Le constat devient donc
non closable, la boucle consomme ses rounds et le flow escalade. Le `.meta` manquant et le
Draft étaient de vrais défauts d'exécution, corrigés ensuite ; ils ne sont pas la cause de
l'escalade final.

## Leçons retenues

### 1. Conformité du stage avant escalade

Règle : une réponse `blocked` qui contredit une règle explicite du template/prompt
(« publie la revue de lane », « never blocked ») est un échec de conformité du stage, pas un
blocage réel. Relancer le stage, ou faire l'action soi-même, puis une seule fois la boucle ;
n'escalader pas sur un constat que le stage refuse de traiter alors que sa consigne l'interdit.

Pourquoi : GH-942, run `210713-8360`. Le coût est ~1 h de flow et une escalade pour un
constat closable en une action de publication.

Skill : `aidp-flow-triage`, section « Leçons apprises des pipelines de test Unity » — phrase
ajoutée après la règle lane-review.

### 2. Topologie de test obsolète dans une réponse d'étape

Règle : si une étape de test propose d'ouvrir Unity sur `W:/wt/PixelHood/lane-test`, la
rejeter : les flows de test AIDP tournent dans `W:/PixelHood` (Editor interactif).
Récupération : `unity_open.ps1` sur `W:/PixelHood`, detach sur le sha PR, `unity-refresh`,
`unity-focus`, rejouer.

Pourquoi : le run `112716-0124` a répondu `blocked: unity-editor` avec le follow-up
« ouvrir Unity sur lane-test », topologie obsolète ; la bonne récupération était
`W:/PixelHood`.

Skill : `aidp-flow-triage`, même section — phrase ajoutée.

## Skills modifiées

- `aidp-flow-triage` : +2 règles dans « Leçons apprises des pipelines de test Unity »
  (conformité avant escalade ; topologie `lane-test` obsolète). Pas de nouvelle skill, pas
  de suppression, pas de modification d'autre skill.

## Leçons écartées

- `.meta` manquants sur les scénarios Playtest : déjà couvert par `pixelhood-unity-playtest`
  (scénarios + `.meta` dans la PR ; jamais écrire un `.meta` à la main) et
  `unity-issue-workflow` (porte (c) : créer les `.meta` via `unity_batch … Reimport` et
  les committer). GH-942 les a clos par un commit `chore(meta)`.
- `dirty-checkout` sur main (3 `.meta` LDtk/Aseprite, 5 fichiers non suivis
  `.claude/skills/unity-worktree-cow`) : déjà couvert par `pixelhood-unity-playtest`
  (bruit Editor, `.git/info/exclude`) et `aidp-flow-triage` (bullet `dirty-checkout`).
  L'incident doctor `checkout_stop` est distinct et n'est pas la cause de l'escalade final.
- `blocked: feel-check` sur CA1/CA2 : déjà couvert par la leçon existante
  (exclure `feel_check` du comptage, statut `manual_validation_required`).
- Absence générale de revue de lane : déjà couvert par la règle lane-review dans
  `aidp-flow-triage`.
- Détails ticket-spécifiques : `PerchTell`, `TellSfxId`, compteur 60, position (14,5),
  PR #943, commits — non généralisables.
- Décisions projet (catalogue audio Grand-duc, flow lite) : relève mémoire AIDP, pas skills
  Hermes.

## Suivi AIDP (hors périmètre Hermes)

Le template `unity-review-fix-lite-sonnet` v5 et la flow `game-test-code-lite-sonnet`
devraient être cohérents : soit une étape `unity-review` dans la flow, soit un fixer qui
publie la revue de lane en mode `merge-review`. Vérifier la version effective chargée par
le binaire installé avant de relancer : un template fichier différent du template binaire
explique le `blocked` observé.
