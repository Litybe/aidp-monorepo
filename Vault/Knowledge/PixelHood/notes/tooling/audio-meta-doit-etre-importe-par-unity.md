---
type: note
domain: tooling
tags: [unity, meta, audio, ci]
agents: [executor, unity-pr-reviewer]
status: active
importance: 0.6
updated: 2026-11-28
source: run:20261128-123054-99b0
---
# Les .wav/.mp3 générés par game-audio n'ont pas de .meta : Unity doit les importer et committer le .meta

## Règle
Le flow game-audio ne contient aucune étape Unity. Un son produit par ce flow n'a donc pas de `.meta`. Le check CI « Unity .meta » (`.github/scripts/check-unity-meta.sh`) échoue alors sur la PR qui ajoute le son.

## Pourquoi
GH-777 : la PR #774 ajoutait `sfx_player_step_wood_v3.wav` sans `.meta`, et le merge a échoué. Le dépôt ne suit aucun `.meta` sous `Assets/Audio` ; seuls les nouveaux écarts font échouer le check.

## Comment appliquer
Importer le fichier dans Unity (batch de la lane, `AssetDatabase.ImportAsset`), puis committer uniquement le `.meta` généré. Ne pas committer les `.meta` parasites (dossiers, autres sons). Ne jamais écrire un GUID à la main, sauf repli documenté.

## Evidence
- 2026-11-28 run:20261128-123054-99b0: GH-777 (issue #777), PR #782 : check « Unity .meta » sur la PR #774 ; test repro Issue777SfxMetaTrackedTests.SfxPlayerStepWoodV3_MetaIsCommitted.
