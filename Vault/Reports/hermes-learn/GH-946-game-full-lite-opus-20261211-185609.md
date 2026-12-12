# Rétrospective GH-946 — flow game-full-lite-opus (2026-12-11)

## Déroulé
- Run 1 `20261211-171524-f354` (unity-implement-lite-opus, executor) : done. PR #948, branche `feat/GH-946`. Compile ok, EditMode 2501/2508, 6 échecs identiques sur main (préexistants), 0 critères non remplis, 0 spec_issues.
- Run 2 `20261211-173912-1cf0` (unity-review-fix-lite-opus, executor) : verdict clean, 4 constats minor (3 spec, 1 code non atteignable), 0 corrigé, lane review done publiée, checks verts. Aucun aller-retour, aucun blocage.

## Leçons retenues (1)
1. **Lane de test sale bloque `unity_lane verify` (exit 2 « checkout refusé »)** — 24 fichiers de bruit de réimport Editor dans `W:/wt/PixelHood/lane-dev` faisaient sortir verify en exit 2. Procédure qui a marché : `git status --short` de la lane avant verify, puis `git stash` du bruit (réversible, jeter ensuite) ; `git reset --hard` rejeté (irréversible). Le skill couvrait déjà le checkout interactif `W:/PixelHood` sale mais pas la lane de unity_lane.
   → `pixelhood-unity-playtest` §« Tests d'un ticket : pièges récurrents », patch d'une puce impérative.

## Leçons écartées (déjà couvertes ou propres au ticket)
- **Compteurs tests audio SFX** (`AudioClipBinderTests.SfxCount` + `SfxCatalogTests.ExpectedCount` à incrémenter avec `SfxIds.All`) : déjà couvert par `unity-csharp-dev` §Audio Unity et `pixelhood-unity-playtest` (« Ajout d'IDs SFX au catalogue »).
- **Baseline unity périmée** (`latest.json` obsolète, échecs préexistants prouvés par un run `--ref main`) : déjà couvert par `pixelhood-unity-playtest` (« Baseline Unity périmée »).
- **`.meta` des scénarios Playtest committés**, mise à jour du fichier figeant le count hors table Fichiers : couverts par `pixelhood-unity-playtest` (§.meta, scénarios issue-<n>-ca<k>).
- **Nommages, valeurs et choix de design du Grand-duc (PerchTell, ids SFX)** : propres au ticket, mémoire AIDP pas skill Hermes.

## Skills modifiées
- `pixelhood-unity-playtest` : 1 patch (règle lane sale → stash avant `unity_lane verify`).
