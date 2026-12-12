# Rétrospective GH-924 — flow `game-code-lite-opus`

## Leçons retenues (3)

### 1. Worktree 502 — incident réseau transient
**Symptôme** : `worktree` step a échoué avec `HTTP 502: git failed: no default branch found on origin`.
**Cause** : proxy GitHub temporairement indisponible lors du fetch du remote.
**Skill mise à jour** : `aidp-flow-triage` — ajout d'une entrée pour ce cas.
**Action** : relancer le flow ; si répété, vérifier que le remote a un `HEAD` pointant sur une branche valide.

### 2. Baseline Unity périmée — `--ref` exige sha complet
**Symptôme** : 6 échecs EditMode non listés dans le fichier de baseline (`latest.json`).
**Cause** : la baseline ne reflétait pas les échecs actuels sur main.
**Skill mise à jour** : `pixelhood-unity-playtest` — ajout d'une règle de vérification.
**Action** : exécuter `unity_lane verify --ref main --filter '<noms;...>'` pour prouver les échecs préexistants ; mettre à jour le fichier de baseline. Le paramètre `--ref` exige un nom de branche complet ou un sha complet (pas un sha court).

### 3. Ajout d'IDs SFX — synchroniser SfxCount
**Symptôme** : ajout d'IDs SFX sans incrémenter le compteur de test.
**Cause** : le test `AudioClipBinderTests.SfxCount` n'a pas été mis à jour.
**Skill mise à jour** : `pixelhood-unity-playtest` — ajout d'une règle dans "pièges récurrents".
**Action** : chercher `SfxCount` ou `ExpectedCount` dans les tests avant d'ajouter un ID, incrémenter la constante, et synchroniser tous les sites. Le test `FileStem_AllSfxIds_UniqueAndValid` casse si le count n'est pas synchronisé.

### 4. Jamais écrire un `.meta` à la main
**Symptôme** : plan mentionnait l'édition manuelle d'un `.meta` de scénario.
**Cause** : les fichiers `.meta` doivent être générés par CI Unity.
**Skill mise à jour** : `pixelhood-unity-playtest` — ajout dans ".meta & Sprite Importer Traps".
**Action** : utiliser `unity_batch Reimport` sur le worktree. Les modifier manuellement casse le suivi de version et introduit des incohérences GUID.

## Skills modifiées
- `aidp-flow-triage` : ajout règle "Worktree step fails with HTTP 502..."
- `pixelhood-unity-playtest` : ajout règles baseline, SfxCount, .meta à la main

## Leçons écartées
- Règles spécifiques aux scénarios Playtest (format issue-685-ca4, timeoutMs 8000) — propre à ce ticket.
- Décision de rejeter certaines hypothèses — relève de la mémoire AIDP, pas d'une leçon technique réutilisable.
