---
type: note
domain: game-design
tags: [biome, identity, npc, quests, economy, merchant]
agents: [planner, analyzer, reviewer]
status: active
importance: 0.6
updated: 2026-11-24
source: doc:Docs/GameDesign/research/metroidvania_best_practices.md
---

# Identité des biomes, PNJ, quêtes et économie

## Identité d'un biome en 3 couches

Visuelle (palette de 3-4 teintes, matériau du sol), mécanique (hazard ou règle propre), sonore (musique, ambiance, pas). Un hazard signature par biome et non partagé tel quel : glace (glissade), lave (rythme de flammes), eau (courant), spores (poison), vent, obscurité. Un biome = une question posée au joueur (timing, précision, exploration, combat), écrite en une phrase dans le brief. Contraste entre biomes voisins (froid/chaud, ouvert/étroit, lent/rapide). Éviter les biomes recolorés : deux biomes qui partagent mécanique et ennemis fusionnent ou se différencient.

## Contenu minimum d'un biome

1 sauvegarde, 1 raccourci, 1 salle "vista", 2-3 secrets, au plus 1 mini-boss et 1 boss. Salle de transition à palette mixte à l'entrée et à la sortie, jamais de coupure sèche. Pas plus de 2 salles de même silhouette de suite. Le premier biome est tolérant et enseigne tout le vocabulaire en 30 min au plus (Forgotten Crossroads, Sunken Glades).

## Tailles indicatives

Avec l'écran 16:9 comme unité : transit 2x1 à 3x1, plateforme, capacité, verrou, save et secret 1x1, combat 2x1 à 2x2, puits 1x2 à 1x3, boss 2 modules de large au moins (cf. `level-design/room-archetypes-and-recipes`). Caméra cadrée par salle.

## PNJ

3 à 6 PNJ récurrents liés à des régions, chacun apparaît au moins 3 fois (introduction, évolution, conclusion). Statut lisible (icône, animation) ; aucun PNJ essentiel caché sans indice. Dialogue de 3 lignes au plus, skippable ; lore optionnel (tablettes, notes) ; journal = une phrase par objectif.

- **Marchand** : un par région ou itinérant, stock évolutif, items utiles jamais obligatoires, près d'une sauvegarde.
- **Cartographe** : vend ou offre la carte de la région, placé au début du biome, repérable à la musique ; prix de rattrapage si on a raté le PNJ, vue minimale toujours gratuite.

## Quêtes

Quêtes annexes "trouver + rapporter" (objet, PNJ ou secret) avec récompense d'upgrade ou d'accès (porte, raccourci, marchand). Les quêtes qui ouvrent des zones donnent un item-clé (verrou souple, toujours indicé). Chaîne de 3 étapes au plus ; chaque étape modifie visiblement le monde (PNJ déplacé, porte ouverte).

## Économie

Monnaie via ennemis et secrets. Une upgrade majeure toutes les 15-25 min de jeu, une achetable par région. Le confort (carte, bancs, marqueurs) peut se monétiser mais jamais être obligatoire pour progresser. Pénalité de mort récupérable (ombre ou monnaie) et bornée.

## Lore

Les textes de lore et le canon vivent dans la bible du jeu, pas dans ces notes génériques. Les briefs de biome renvoient à la bible pour les noms et l'histoire.
