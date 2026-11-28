---
type: note
domain: tooling
tags: [playtest, scenario, assert, withinMs]
agents: [unity-playtester, unity-issue-implementer]
status: active
importance: 0.6
updated: 2026-11-24
source: run:20261116-102257-3eb0
---
# Playtest : les asserts sont évalués après la dernière étape

## Règle
Dans un scénario Playtest, le bloc `assert` est évalué une fois, après la dernière étape. Une assertion sans `withinMs` est lue une seule fois à cet instant. `withinMs` signifie : vrai au moins une fois dans les N ms qui suivent la fin des étapes. Aucune assertion ni attente conditionnelle n'est possible dans `steps` (refusé par `ScenarioParser.ParseStep`). `{"wait":0}` est accepté.

## Pourquoi
Une lecture à deux instants (ex. T-8 à 1 300 ms et 1 800 ms) demande deux scénarios. La simulation part du même état seulement si chaque système persistant (DontDestroyOnLoad, statique) se remet à zéro au déchargement de scène (cf. playtest-runner-single-scene-unloads) ; sinon deux scénarios ne sont pas équivalents à deux lectures. Une forme `assert`/`wait`/`assert` dans `steps` n'existe pas.

## Où
Runner : `com.aidp.playtest` `Runtime/Services/PlaytestRunner.cs` l.100-122 et l.248-271. Parser : `ScenarioParser.ParseStep`.

## Piège associé
Dans un test EditMode qui lit un scénario JSON par regex, une chaîne C# ordinaire `"\s"` ou `"\d"` ne compile pas (CS1009). Utiliser une chaîne verbatim `@"..."`.

## Evidence
- 2026-11-16 run:20261116-102257-3eb0: GH-477 / PR #479, Docs du plan plan.md §Faits (PlaytestRunner.cs l.100-122, 248-271) et repro dfca4f91 : le scénario ca5 sans assertion withinMs échouait. Erreur CS1009 relevée à la relecture de Issue462RecoverPauseScenarioTests.cs l.25.
