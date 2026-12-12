---
key: GH-930
flow: game-code-lite-hydrogen
run: 20261209-172007-b6b4
status: done
---

# Rétrospective — GH-930 (game-code-lite-hydrogen)

## Résultat

Flow terminé `done`, PR draft #933 (`feat/GH-930`). 0 critère non rempli, 0 `spec_issues`, compilation Unity OK, EditMode 2501/2508 avec 0 échec nouveau (6 préexistants sur `main`, 1 ignoré).

## Leçons retenues

1. **Asset Unity sérialisé édité à la main** — copier le bloc exact d'une entrée voisine, jamais inventer de champ. Un champ absent de la classe est ignoré silencieusement à l'enregistrement : l'asset paraît valide et l'entrée reste sans clip, sans erreur. `SfxCatalog.asset` ne définit pas `m_Clip` mais la liste `_clips: []` ; ajouter `m_Clip: {fileID: 0}` aurait laissé les deux sons muets sans diagnostic.
2. **Scénario Playtest : le scénario le plus récent fait foi** — le dépôt mélange les emplacements de `spawn` (`setup` pour préparer l'arène, `steps` pour y être présent aux premières actions). Copier la structure du plus récent plutôt que celle d'un exemple ancien évite un test qui ne se comporte pas comme prévu.

## Skills modifiées

- `pixelhood-unity-playtest` v1.0.0 → v1.1.0 : deux règles ajoutées dans « Tests d'un ticket : pièges récurrents », à côté des règles SFX déjà présentes (sync de `SfxCount`) et baseline périmée.
  - Pourquoi : c'est la skill qui couvre déjà les pièges SFX et EditMode de ce type de ticket ; les deux leçons s'y accrochent naturellement et évitent une skill new.
  - Vérifié : aucune règle équivalente n'existait déjà (`SfxCatalog`, `_clips`, `m_Clip` absents ; le placement `spawn` n'était pas documenté).

## Leçons écartées

- **Baseline Unity périmée** (5 échecs préexistants absents de `latest.json`) : déjà couvert par la skill (`unity_lane verify --ref main`, mise à jour du baseline après vérification) et déjà retenu dans GH-928. Aucune modification.
- **Mise à jour de `SfxCount` 58→60 dans le test** : déjà couvert par la bullet « Ajout d'IDs SFX au catalogue » et déjà retenu dans GH-928. Aucune modification.
- **Câblage SFX** (`SfxIds`, `SfxCatalog.asset`, `TellSfxRules`, `PerchAi`) : code métier spécifique au ticket, pas une leçon générale.
- **CA-1 / CA-2 quasi identiques** (mêmes preuves) : redondance de spécification, pas de piège technique.
- **Suivi « exécuter `unity-test` sur les scénarios »** : action de pipeline restante, pas une erreur d'agent.