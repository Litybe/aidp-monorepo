---
type: note
domain: game-design
tags: [index, global]
agents: []
status: active
importance: 0.3
updated: 2026-11-11
source: knowledge:index
---

# Index des notes globales

Notes de connaissance communes à tous les projets, classées par domaine.

## unity (9 notes)

- [[architecture-folders-and-dependencies]] : Architecture Unity : arborescence, couches et sens des dépendances
- [[configuration-data-and-input]] : Configuration (ScriptableObject, JSON), Input System, UI et build
- [[gc-allocation-and-pooling]] : Zéro allocation par frame, pooling et physique sans GC
- [[lifecycle-and-update-loops]] : Cycle de vie Unity et boucles Update / FixedUpdate / LateUpdate
- [[null-checks-unity-objects]] : Null et objets Unity : pourquoi `?.` et `??` sont interdits sur UnityEngine.Object
- [[pixel-perfect-camera]] : Pixel perfect camera : PPU, résolution de référence et rendu net
- [[serialization-and-inspector]] : Sérialisation, Inspector et recherche d'objets
- [[shader-urp-structure-srp-batcher]] : Shaders URP : structure, passes et compatibilité SRP Batcher
- [[shader-variants-precision-gpu-performance]] : Shaders : keywords et variantes, précision, performance GPU, compute

## csharp (7 notes)

- [[constants-and-no-magic-values]] : Zéro magic number, zéro magic string : const, static readonly, configuration
- [[csharp-language-version-and-naming]] : C# dans Unity : version du langage, nommage, types et méthodes
- [[feature-walkthrough-layers]] : Une feature de bout en bout : de Model à Scope (exemple leaderboard)
- [[linq-async-errors-and-disposal]] : LINQ, async, gestion d'erreurs, events et IDisposable
- [[unity-csharp-review-checklist]] : Checklist de revue Unity C# (grille de relecture et d'audit)
- [[vcontainer-injection-and-entry-points]] : VContainer : injection, entry points, création à l'exécution
- [[vcontainer-lifetime-scopes]] : VContainer : LifetimeScope, durées de vie et enregistrement

## pixel-art (13 notes)

- [[anti-aliasing-and-dithering]] : Anti-aliasing manuel et dithering
- [[autotiles-wang-blob]] : Autotiles : side12, wang16, blob47 et masques de voisinage
- [[character-proportions-templates]] : Proportions de personnages et gabarits par taille de canevas
- [[common-mistakes-checklist]] : Erreurs classiques du pixel art (checklist symptôme, correction)
- [[hue-shifted-ramps]] : Ramps hue-shiftées (hue shifting) et construction de palette
- [[line-and-cluster-rules]] : Lignes propres, clusters et bruit (jaggies, doubles, orphelins)
- [[outline-styles]] : Styles de contour (outline) et lisibilité
- [[palette-enforcement-and-variants]] : Imposer une palette et fabriquer des variantes de couleur
- [[readability-and-silhouette]] : Lisibilité, silhouette et hiérarchie visuelle
- [[review-scoring-and-lint]] : Revue d'un asset pixel art : mesures, notation et boucle de correction
- [[shading-and-light]] : Ombrage et lumière en pixel art (shading)
- [[sprite-build-passes]] : Construction d'un sprite par passes (workflow brief vers export)
- [[tileset-variation-and-parallax]] : Tuiles, variation, props et parallaxe : éviter l'effet grille

## pixel-animation (9 notes)

- [[dash-hurt-death-timings]] : Dash, dégât (hurt) et mort : séquences et durées
- [[fx-animation-recipes]] : Effets (FX) pixel art : feu, fumée, explosion, magie, eau
- [[idle-breathing-timings]] : Idle et respiration : frames, durées et mouvement secondaire
- [[jump-fall-land-timings]] : Saut, chute et réception (jump, fall, land) : tags, frames et durées
- [[loops-anchor-and-frame-reduction]] : Boucles, ancre, audit d'animation et format imposé
- [[melee-attack-timings-and-smears]] : Attaque mêlée : anticipation, smears, impact et récupération
- [[run-cycle-timings]] : Cycle de course (run cycle), grimpe, poussée et autres boucles de déplacement
- [[twelve-principles-in-pixels]] : Les 12 principes de l'animation adaptés au pixel art
- [[walk-cycle-timings]] : Cycle de marche (walk cycle) : poses, timings et réductions

## level-design (10 notes)

- [[ability-gates-and-backtracking]] : Ability gates et backtracking : verrous de capacités qui motivent le retour
- [[doors-transitions-and-safe-zones]] : Portes, transitions de salle et zones de sécurité
- [[enemy-placement-and-encounter-density]] : Placement des ennemis et densité de rencontres par type de salle
- [[loops-shortcuts-and-dead-ends]] : Boucles, raccourcis, impasses et hubs
- [[platforming-metrics-and-gap-design]] : Métriques de plateformage : concevoir sous le maximum du joueur
- [[room-anatomy-silhouette-and-variation]] : Anatomie d'une salle : taille, silhouette, variation moves et brief
- [[room-archetypes-and-recipes]] : Archétypes de salles : recettes par rôle
- [[save-points-pacing-and-onboarding]] : Sauvegardes, rythme de progression, onboarding et collectibles
- [[secrets-and-visual-language]] : Secrets, langage visuel des obstacles et lisibilité du chemin
- [[world-graph-and-lock-and-key]] : Le monde comme graphe : nœuds, arêtes, verrous et clés

## game-design (6 notes)

- [[ability-set-and-progression-rhythm]] : Ensemble de capacités et rythme de déblocage
- [[biome-identity-and-npc-economy]] : Identité des biomes, PNJ, quêtes et économie
- [[boss-design-structure]] : Conception d'un boss : structure, phases, arène et récompense
- [[enemy-design-roles-and-readability]] : Conception des ennemis : rôles, comportement unique et lisibilité
- [[melee-combat-feel-hitstop-iframes]] : Combat mêlée : hit-stop, knockback, i-frames et télégraphes
- [[platformer-game-feel-coyote-buffer]] : Game feel d'un platformer : coyote time, jump buffer, saut variable

## tooling (9 notes)

- [[aseprite-mcp-recipes-and-pitfalls]] : Aseprite MCP : choix des outils, recettes et pièges
- [[ldtk-cli-workflow]] : LDtk : travailler une map par la CLI en sécurité
- [[ldtk-format-and-autolayers]] : LDtk : structure du fichier, IntGrid, auto-layers et entités
- [[pixellab-characters-and-animation]] : Pixellab : créer et animer un personnage
- [[pixellab-delivery-to-unity-and-acceptance]] : Pixellab vers Unity : livraison, critères d'acceptation et ordre de travail pro
- [[pixellab-items-ui-and-icons]] : Pixellab : items, icônes et éléments d'interface
- [[pixellab-prompts-and-hard-constraints]] : Pixellab : écrire les prompts et faire respecter les contraintes dures
- [[pixellab-tilesets-maps-and-tile-animation]] : Pixellab : tilesets, animation de tuiles et aide à la création de maps
- [[pixellab-tool-selection-and-cost-policy]] : Pixellab : choix du meilleur outil, politique de coût et cohérence de style
