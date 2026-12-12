---
aidp: report
kind: hermes-learn
ticket: GH-947
flow: game-full-lite-hydrogen
status: failed
date: 2026-12-12
---

# Rétrospective d'apprentissage — GH-947 (game-full-lite-hydrogen)

## Synthèse du flow
- Statut final : `failed` (étape `implement`, run `20261211-230502-8a3c`).
- Run 1 (`20261211-202431-dec8`, `unity-implement-lite-hydrogen`) : SUCCÈS complet. PR draft #949 créée sur `feat/GH-947`, SFX Grand-duc câblés, EditMode 2502/2509 (6 connus), scénarios Playtest livrés.
- Run 2 (`20261211-205720-0d3c`, `unity-review-fix-lite-hydrogen`) : `cancelled` via abort API utilisateur (seq 15979). Dossier `executor/` vide normal.
- Run 3 (`20261211-230502-8a3c`, `unity-implement-lite-hydrogen`) : ÉCHEC immédiat (2 min, 0 token, `executor/` vide). Cause dans `state.db` (`runs.native`) : `workspace path is outside the allowed roots`.
- Runs flow-doctor suivants (`20261211-230947-d8a8`, `20261211-232728-b3e4`) : également refusés avec la même raison `workspace path is outside the allowed roots`.

## Leçons retenues (2)

1. **Distinction échec refus vs annulation sur dossier de stage vide** :
   - Un dossier `executor/` vide peut provenir d'une annulation (`run cancelled` suite à `abort by api`) ou d'un refus de lancement par la gateway (`runs.native.reason`).
   - Ne jamais chercher de logs d'agent ni tenter de reconstruire un verdict/reply absent quand la session n'a jamais été admise ou a été annulée par l'humain.

2. **Échec en cascade du doctor sur altération de `daemon.allowed_roots`** :
   - Le flow-doctor s'exécute lui aussi comme un run natif et passe le même contrôle `allowed_roots` sur son propre workspace (`<vault>/.../doctor/...`).
   - Quand le doctor échoue avec la même raison que le run diagnostiqué (`workspace path is outside the allowed roots`), la cause racine est globale à la configuration de la gateway (`~/.aidp/config.json`), pas propre au ticket ni au code du projet.

## Skills modifiées
- `aidp-flow-triage` (patch) :
  - Ajout d'une directive de classification préalable de tout stage dir vide via `runs.native.reason` et `flow_journal` (distinguer refus système vs annulation utilisateur).
  - Ajout de la règle de détection doctor en cascade refusé par `allowed_roots`.

## Leçons écartées
- *Séparateurs mixtes dans `workspace_root`* : écartée car le Run 1 (`done`) présentait déjà `W:/wt\PixelHood\GH-947\.worktree` sans blocage ; la cause réelle du refus est la modification de `daemon.allowed_roots`.
- *Câblage SFX Grand-duc / AudioClipBinderTests* : écartée car spécifique au ticket #947 (procédure standard déjà maîtrisée et passée au Run 1).
