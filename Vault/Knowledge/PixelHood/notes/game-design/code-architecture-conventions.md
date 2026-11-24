---
type: note
domain: game-design
tags: [architecture, conventions, fsm, tests, unity]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer, executor]
status: active
importance: 0.85
updated: 2026-11-24
source: doc:CLAUDE.md
---

# PixelHood : conventions d'architecture du code

## Machine à états du joueur

La FSM du joueur utilise Animancer et vit dans `Character/PlayerScript/AnimencerFMS`. Chaque état déclare une `StatePriority` parmi Low, Medium, Hight (orthographe du code : ne pas corriger). Une transition n'est acceptée que vers un état de priorité supérieure ou égale, sauf annulation explicite.

## Singletons et événements

Legacy existant, ne pas étendre : le nouveau code suit _global (VContainer, découpage par couche, interface à côté de l'implémentation, pas de singleton statique ni de bus statique). Voir `_global/csharp/vcontainer-lifetime-scopes.md` et `_global/unity/lifecycle-and-update-loops.md`.

Dette existante : `GameManager.Instance` est initialisé avant tout le reste grâce à `[DefaultExecutionOrder(-10000)]`. Les événements statiques existants s'abonnent dans `OnEnable` et se désabonnent dans `OnDisable`, sans exception, pour éviter les fuites et les appels sur objets détruits.

## Orthographe héritée

Garder les identifiants existants même fautifs (Enemie, Rigibody, StatControler, Hight) : les renommer casse les références de sérialisation et les prefabs.

## Organisation des dossiers

Legacy existant, ne pas étendre : l'arborescence actuelle est par domaine, avec sous-dossiers `Models/` et `Interface/` sous `Assets/Scripts`. Le nouveau code suit _global (découpage par couche, interface à côté de l'implémentation, cf. `_global/unity/architecture-folders-and-dependencies.md`). Pas d'enum imbriqué dans une classe : un enum par fichier dans `Models/`.

## Physique et entrées

La physique s'exécute en `FixedUpdate`, la lecture des entrées en `Update`. Ne pas mélanger : l'entrée est mémorisée en `Update` puis consommée en `FixedUpdate`.

## Tests

Legacy existant, ne pas étendre : les tests EditMode actuels sont dans `Assets/Scripts/Tests/Editor`, namespace `Tests.Editor`. Le nouveau code suit l'organisation des tests de _global (cf. `_global/unity/architecture-folders-and-dependencies.md` et `_global/csharp/unity-csharp-review-checklist.md`).

## Interdits

Ne pas modifier le code tiers (plugins, packages importés). Ne jamais supprimer un fichier `.meta` : il porte le GUID des références. Toute nouvelle fonctionnalité réutilise les services existants avant d'en créer.

## Direction artistique par défaut

Palette Rosy 42 (42 couleurs) pour toute génération Pixellab du projet, `view="side"`, rendu Pixel Perfect 480 x 270. Un asset hors palette est refusé en revue.
