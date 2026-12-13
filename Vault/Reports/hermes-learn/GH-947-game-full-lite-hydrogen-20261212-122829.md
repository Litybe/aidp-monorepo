# Rétrospective d'apprentissage — GH-947, flow game-full-lite-hydrogen

Flow : `failed` à l'étape finale `review_fix` (reason `pipeline-failed`, détail `pipeline run failed`).

## Faits d'artefacts

- 2 runs implement (`20261211-202431-dec8`, `20261212-104303-cb9c`) : vert — PR #949 draft, compile ok, EditMode 2502/2509 (6 échecs préexistants dans `.github/unity-known-failures.txt`), 0 critère non rempli, 0 spec_issues.
- Run implement `20261211-230502-8a3c` : `executor/` vide (aucune session produite) ; flow aborté par api entre-temps.
- Run review-fix `20261211-205720-0d3c` : `executor/` vide (première tentative review_fix, rien produit).
- Run review-fix `20261212-105718-2948` : COMPLET — `result.json` verdict `clean`, pushed false, lane_review publiée (review PR #949, commit f1a6e69a, verdict `done`), checks CI verts, 0 finding. `reply.md` status `completed`.
- Doctor : incident `GH-947/review_fix@0` — cause rapportée `pipeline run failed`, résultat `capped — 2 investigations of GH-947 in 24 h: cap 2 reached`. La 1re investigation du docteur avait déjà échoué (`workspace path is outside the allowed roots`).

Le travail demandé (sons de télégraphe du Grand-duc câblés + revue) est FAIT et vérifié sur la PR #949 ; le statut `failed` du flow ne reflète pas un échec de l'agent review-fix (son dernier run est `clean` avec lane review publiée) mais un enrobage pipeline/doctor : première tentative review_fix sans session, puis plafond du docteur atteint, aucune investigation restante.

## Leçons retenues (1)

1. **Étape marquée `failed` mais `result.json` du dernier run valide (verdict + lane_review) → ne jamais relancer l'agent de l'étape.** Comparer les run dirs du même step : un `executor/` vide sur une tentative = session jamais produite (refus/abort), et la tentative suivante peut avoir réussi alors que le flow enveloppe quand même `pipeline-failed`. Le triage vise alors la couche run/doctor (validation du run, plafond d'investigations `capped — N in 24 h` dans `doctor/<key>_<step>_<iter>/comment.md`), pas l'agent ; triage manuel via `state.db`, puis `aidp flow retry` avec le user.
   - Appliquée dans : skill `aidp-flow-triage` (nouvelle puce de triage, section procédure).
   - Pourquoi réutilisable : le pattern « dernier run complet = travail fait, échec = enrobage » se reproduira sur tout flow multi-tentatives ; relancer l'agent aurait re-payé un run (~coût hydrogen + lane) pour le même verdict `clean`.

## Skills modifiées

- `aidp-flow-triage` : patch (1 règle impérative + pourquoi) — ajout du cas « stage failed / result.json valide sur le dernier run / doctor capped ».

## Leçons écartées

- Contenu métier (SfxIds, SfxCatalog, TellSfxRules, PerchAi, compteurs 58→60) : spécifique au ticket GH-947, déjà couvert par unity-csharp-dev et le pipeline.
- Les 6 échecs EditMode préexistants : déjà traités par la règle « échecs préexistants sur main » d'aidp-flow-triage (baseline/known-failures) — redondant.
- Refus d'investigation du docteur (`workspace path is outside the allowed roots`) : leçon déjà présente dans aidp-flow-triage (fingerprint `allowed_roots`).
- Cap docteur 2/24 h en soi : couvert par la même nouvelle règle ; pas de skill séparée.
