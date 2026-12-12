# Rétrospective d'apprentissage — GH-942 / game-test-code-lite-sonnet

## Résumé du flow
- **Ticket** : GH-942 (Sons de télégraphe Grand-duc)
- **Flow** : `game-test-code-lite-sonnet` (lite sonnet test flow)
- **Statut final** : `escalated` à l'étape `checkout_stop`
- **Runs** : 5 pipelines enchaînés (implement → review-fix → test prepare/test → test-lite-sonnet)

## Chronologie clé
1. **implement** (10:00) : PR #943, compile OK, 6 échecs EditMode (5 hors périmètre + 1 connu), 0 critères non remplis. Hypothèse : fix `SfxCount 58→60` dans tests.
2. **review-fix** (10:16) : Revue clean (60 IDs = 60 catalogue = compteurs tests). Sous-agent review timeout 16 min → revue ciblée manuelle par l'orchestrateur (compteurs, diff stat).
3. **test prepare** (10:37) : Conteneur sans `gh` CLI → `pr=null`, `test_round=1` inféré. CA1/CA2 tagués `feel_check` → pas de scénarios automatisés.
4. **test** (10:37) : `blocked: feel-check` — critères `feel_check` sans scénario, pas de PR → pas GHA/commentaire.
5. **test-lite-sonnet** (11:27) : CI vertes (EditMode 2508, PlayMode 407). Scénarios `issue-942-ca1/ca2` présents mais **non joués** : `unity-focus editor_found false` ×2 (aucun Unity ouvert). `passed=false` → `needs_review`.
6. **checkout_stop** : escalade finale.

## Leçons réutilisables extraites

### 1. Critères `feel_check` bloquent le pipeline de test automatisé
**Constat** : CA1 et CA2 tagués `feel_check` → pas de scénarios écrits → test stage `blocked: feel-check` → flow escalade.
**Skill concernée** : `aidp-flow-triage` — **règle déjà existante** (§ "Leçons apprises des pipelines de test Unity" : "Critères feel_check bloquent le pipeline de test"). Le flow confirme la règle : un pipeline de test ne doit PAS s'arrêter sur `blocked: feel-check` mais terminer en `manual_validation_required` avec liste des CA-n concernés.

### 2. Unity Editor doit être vérifié ouvert AVANT tout run PlayMode / scénarios
**Constat** : `unity-test-lite-sonnet` a des suites CI vertes mais scénarios sautés car `unity-focus editor_found false` ×2.
**Skill concernée** : `pixelhood-unity-playtest` — **règle déjà existante** (§ "Unblocking Unity Editor Before PlayMode" : vérifier `unity_open.ps1` avant toute session PlayMode). Le flow confirme : sans Editor ouvert sur le bon checkout, les scénarios `feel_check` ne peuvent pas être validés.

### 3. Stage `prepare` en conteneur ne résout pas la PR sans `gh` CLI
**Constat** : `prepare` infère `pr=null`, `test_round=1` → pas de GHA, pas de commentaire PR, round inconnu.
**Skill concernée** : `aidp-flow-triage` — **règle déjà existante** (§ "Stage prepare ne résout pas la PR sans gh CLI"). Le flow confirme : le numéro de PR doit être propagé via le contexte du flow ou déduit hors conteneur.

### 4. Récupération sur timeout sous-agent de revue : revue ciblée manuelle
**Constat** : Sous-agent review timeout 16 min → orchestrateur fait revue ciblée sur points vérifiables (compteurs `SfxCount`/`ExpectedCount`, diff stat).
**Skill concernée** : `aidp-flow-triage` — **règle déjà existante** (§ "Leçons apprises des sous-agents" : "Échec/timeout de sous-agent de revue"). Le flow confirme le pattern de récupération.

### 5. Synchronisation compteurs SFX avant implémentation
**Constat** : Implémentation a dû corriger `SfxCount 58→60` dans `AudioClipBinderTests` (cassé par `SfxIds.All`).
**Skill concernée** : `unity-csharp-dev` — **règle déjà existante** (§ "Audio Unity" : "mettre à jour les compteurs de tests associés"). Le flow confirme : chercher les totaux figés (`rg "SfxCount|ExpectedCount"`) AVANT de coder.

## Conclusion
**Aucune nouvelle leçon généralisable** — les 5 patterns observés sont déjà documentés dans les skills existantes. Le flow GH-942 est une **confirmation empirique** des règles déjà présentes dans :
- `aidp-flow-triage` (feel-check, prepare/PR, récupération sous-agent)
- `pixelhood-unity-playtest` (Editor ouvert obligatoire)
- `unity-csharp-dev` (compteurs SFX)

Aucune modification de skill n'est nécessaire.
