# Rétrospective d'apprentissage — GH-946 / game-test-code-lite-opus

Flow `game-test-code-lite-opus`, statut final `escalated` (étape `review_failed_escalate`).
Runs analysés : 20261211-171524 (implement), 173912 + 191023 + 201048 (review-fix), 182432 + 193336 (unity-test), 190257 + 200306 (merge-review).

## Chronologie du blocage

Code et tests verts à chaque tour (EditMode 2508 / PlayMode 407, 0 échec nouveau, CA-1/CA-2/CA-3 prouvés). L'escalade vient exclusivement de la gate `not_draft` :

1. `190257` merge-review : `need-fix` — seul le check `github` échoue (CI `IN_PROGRESS` + PR #948 en draft). Le verdict applique le contrat C9 mécaniquement.
2. `191023` review-fix : attend la CI (`gh pr checks --watch` → SUCCESS), publie la lane review round 2… puis verdict `fixed` alors que le finding draft reste `open` (le stage est interdit d'undraft).
3. `200306` merge-review : `need-fix` à l'identique (draft seul, CI verte).
4. `201048` review-fix : escalade `human: gh pr ready 948`.

Le verdict `fixed` de l'étape 2 (finding non clos) a fait rejouer un tour complet de merge-review pour la même conclusion. Une escalade immédiate à l'étape 2 aurait économisé un merge-review entier (prepare + review + verdict).

## Leçon retenue (1)

**Need-fix de merge-review dont le seul check en échec est la gate github (PR draft `not_draft`, CI `IN_PROGRESS`) : ce n'est pas un constat de code, la boucle fix → test → review ne peut pas le clore.** Check CI en cours → attendre puis relancer la merge-review ; PR draft → action auteur `gh pr ready <PR>` puis relancer merge-review/verdict sur le même head. Et un review-fix ne rend jamais `fixed` tant qu'un finding reste open et hors de sa portée : il escalade immédiatement, sinon la merge-review rejuge `need-fix` à l'identique et le flow brûle un round avant d'escalader au même point.

- **Skill modifiée : `aidp-flow-triage`** (patch, section merge-review). La règle existante « need-fix de merge-review doit reboucler » ne distinguait pas les findings de gate des findings de code ; c'est exactement le cas qui a produit l'escalade `review_failed_escalate`. La règle est le mécanisme général (gates github), pas la décision AIDP « un fixer ne peut pas undraft » (celle-là reste une convention AIDP, déjà proposée en memory-proposal par le verdict).

## Leçons écartées (déjà couvertes ou non généralisables)

- **Baseline de tests périmée** (`latest.json` cf697b16 obsolète, `known_on_base=false` partout) : déjà couvert par `pixelhood-unity-playtest` (« Baseline Unity périmée : `unity_lane verify --ref main --filter` ») ; le flow a appliqué la règle correctement.
- **Bruit de réimport d'une lane avant verify** (stash au lieu de reset) : déjà couvert par `pixelhood-unity-playtest` (« unity_lane verify sur une lane de test sale »).
- **Compteurs SFX** (`AudioClipBinderTests.SfxCount` 58→60) : déjà couvert par `unity-csharp-dev` (section Audio Unity) et `pixelhood-unity-playtest`.
- **Résultats de scénarios périmés avant relance** (purge requête + résultat) : déjà couvert par `pixelhood-unity-playtest` (« Jouer un scénario existant »).
- **Artefact CI conservé sur un head décalé de scénarios seuls** : déjà couvert (`pixelhood-unity-playtest`, « Reprise d'un stage interrompu »).
- **Contrat C9 du verdict merge-review** (copie de findings.json, jamais re-juger) : mécanique AIDP interne, déjà capturée en memory-proposal AIDP ; pas une leçon Hermes.
- **Constats minor laissés ouverts** (F2 état non atteignable) : jugement correct (plus petit changement), pas une leçon.
- **Numérotation des rounds de test** (1 + commentaires unity-test) : détail ponctuel.

## Effet

- `aidp-flow-triage` : 1 patch (règle gate github need-fix + verdict `fixed` interdit avec finding open hors de portée).
- Aucun dépôt ni état AIDP modifié.
