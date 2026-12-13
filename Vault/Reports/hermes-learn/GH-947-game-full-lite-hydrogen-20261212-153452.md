# Rétrospective d'apprentissage — GH-947 (game-full-lite-hydrogen)

## Ticket
- **GH-947** : Implémentation SFX Grand-duc (2 ids, catalogue, règles, scénarios Playtest)
- **Flow** : `game-full-lite-hydrogen` (implement → review-fix → to_test → clean)
- **Statut final** : `done` (dernière étape `None`, détail `done`)

## Chronologie des runs
| Run | Pipeline | Étapes | Résultat |
|-----|----------|--------|----------|
| 20261211-202431-dec8 | unity-implement-lite-hydrogen | executor | **Échec** — `workspace path is outside the allowed roots` (chemin `W:/wt\\PixelHood\\GH-947\\.worktree` avec backslashes échappés) |
| 20261211-205720-0d3c | unity-review-fix-lite-hydrogen | executor | Exécuteur vide (échec précoce) |
| 20261211-230502-8a3c | unity-implement-lite-hydrogen | executor | Exécuteur vide |
| 20261212-104303-cb9c | unity-implement-lite-hydrogen | executor | **Succès** — réutilisation commit/PR existant, nettoyage CRLF/reimport, compteur SFX mis à jour |
| 20261212-105718-2948 | unity-review-fix-lite-hydrogen | executor | **Succès** — revue propre, verdict `clean`, PR #949 prête |

## Leçons réutilisables (3)

### 1. Normaliser les chemins workspace en slash avant dans les templates JSON/YAML
**Constat** : Le premier run a échoué car le champ `workspace` du `native-run.json` contenait `W:/wt\\PixelHood\\GH-947\\.worktree` (backslashes échappés JSON). Le gate `allowed_roots` (résiduel bien que censé être retiré ≥ 8.3.0) a rejeté ce chemin comme « outside allowed roots ». Le run réussi utilise `W:/wt/PixelHood/GH-947/.worktree` (slash avant).
**Règle** : Dans tout template de pipeline, config AIDP ou `context.json` généré, écrire les chemins Windows avec **slash avant** (`/`) et non backslash (`\`), même sous Windows. L'échappement JSON transforme `\` en `\\` et casse la validation de chemin.
**Skill concernée** : `aidp-flow-triage` (déjà documenté pour le gate `allowed_roots`, ajoute la normalisation slash).

### 2. Cap d'investigation flow-doctor (2/24h) → triage manuel via `state.db`
**Constat** : Le 2e échec (review-fix) a atteint le cap « 2 investigations of GH-947 in 24 h: cap 2 reached ». Le doctor n'investigue plus ; le flow reste bloqué.
**Règle** : Quand `doctor` signale `capped — N investigations in 24 h`, ne pas attendre. Lire `D:/AIDP/gateway/state.db` (table `runs.native` → `reason`, `sessionIds`, `attempts`) et proposer `aidp flow retry <step>` ou `abort_dead_flow_and_requeue` selon l'état du worktree.
**Skill concernée** : `aidp-flow-triage` (déjà documenté, confirme la procédure).

### 3. Nettoyage systématique CRLF/reimport Unity avant `unity_lane verify`
**Constat** : Le run réussi a nettoyé 20 fichiers modifiés non stagés (bruit CRLF + réimport Unity) par `git checkout -- .` avant de lancer `unity_lane verify`. Sans cela, la lane `dev` bloque sur `exit 2: untracked working tree files would be overwritten` (`.meta` non suivis) ou `local changes would be overwritten by checkout` (fichiers suivis réimportés).
**Règle** : Dans tout worktree Unity (`W:/wt/.../.worktree` ou `W:/PixelHood`), **avant toute vérification** (`unity_lane verify`, `unity_batch`, compilation), exécuter `git checkout -- .` pour purger le bruit d'éditeur. Ne jamais committer ce bruit. Les `.meta` générés par Unity pour de nouveaux assets doivent être ajoutés *avant* le premier verify (via `unity_batch Reimport` + `git add`).
**Skill concernée** : `unity-issue-workflow` (déjà documenté §10d, confirme le pattern).

## Leçons écartées (spécifiques au ticket)
- Mise à jour `AudioClipBinderTests.SfxCount` 58→60 : déjà couverte par la règle d'intégrité catalogue SFX dans `unity-csharp-dev` (§ Audio Unity).
- Réutilisation commit/PR existant : pattern déjà documenté dans `unity-issue-workflow` §8.
- Scénarios Playtest `.meta` : déjà couvert §10d.

## Modifications de skills
| Skill | Action | Raison |
|-------|--------|--------|
| `aidp-flow-triage` | `patch` : ajouter règle normalisation slash avant dans chemins workspace | Prévenir l'erreur `outside allowed roots` due à échappement JSON |
| `aidp-flow-triage` | (déjà présent) cap investigation → triage manuel `state.db` | Confirmé, pas de modif |
| `unity-issue-workflow` | (déjà présent) `git checkout -- .` avant verify | Confirmé, pas de modif |
| `unity-csharp-dev` | (déjà présent) compteur SFX | Confirmé, pas de modif |

## Verdict
3 leçons réutilisables extraites. 1 skill patchée (`aidp-flow-triage`). Les 2 autres leçons confirment des règles existantes.