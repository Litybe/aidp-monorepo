## Description
RM-2.5 : étape de beat `ActorFade` (fondu d'opacité d'un acteur, passable) et déclencheur `BeatTriggerKind.QuestItem` (beat lancé au ramassage d'un `QuestItemType`). Règles pures dans `BeatRules` (`FadeAlpha`, `PercentToAlpha`, `TryParseQuestItem`), `BeatActor.FadeTo/Alpha`, sonde `actors`, fixture `BeatActorFixture`, beats de test BEAT-93/94 et scénarios `issue-592-ca5..ca10`.

## Critères d'acceptation
- CA-1 : `BeatRules.FadeAlpha/PercentToAlpha`, test `FadeAlpha_MidwayAndZeroDuration_ReturnsExpected`
- CA-2 : `BeatRules.Validate`, test `Validate_ActorFadeIdAndRange_ReturnsErrorOrNull`
- CA-3 : `BeatRules.SkipOutcome`, test `SkipOutcome_ActorFade_RunsWhenSkipping`
- CA-4 : `BeatRules.TryParseQuestItem`, test `TryParseQuestItem_NamesAndInvalid_ReturnsExpected`
- CA-5/6/7 : `BeatPlayer.RunStep` (cas `ActorFade`) + `BeatActor.FadeTo` ; scénarios `issue-592-ca5/6/7.json` (à jouer par `unity-test`)
- CA-8 : `ActorsProbe` ; test `ActorsProbe_NoActors_ReturnsDefaults` + `issue-592-ca8.json`
- CA-9/10 : `BeatTrigger` kind `QuestItem` + `BeatActorFixture.prefab` ; `issue-592-ca9/10.json`

## Vérification
`unity_lane verify --lane dev --tests EditMode` : compile ok ; EditMode 1811 tests, 1807 passés, 4 échecs préexistants sur main (MusicIntensityTests ×2, MusicPlaceTests.EnterRoom_GatedPlace_KeepsTrackAppliesLayer, VeilleeSpriteTests.FlamesAndPins_UseTheVeilleePalette), 0 nouveau. PlayMode : non lancé (scénarios pour `unity-test`).

## Actions manuelles dans l'éditeur
Aucune (prefab créé via `unity_batch.py`).

## Observabilité pour le test Unity
Sonde `actors` (perrineVisible/Alpha, aiguilleVisible/X, veneurVisible) ; sondes existantes `beat`, `questItems` ; commandes `spawn`, `playBeat`, `setFlag`, `teleport`, `hold`.

Closes #592

🤖 Generated with [Claude Code](https://claude.com/claude-code)
