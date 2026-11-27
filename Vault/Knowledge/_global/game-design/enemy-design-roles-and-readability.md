---
type: note
domain: game-design
tags: [enemies, roles, readability, variants, telegraph]
agents: [planner, analyzer, reviewer, pixel-art-director]
status: active
importance: 0.7
updated: 2026-11-24
source: doc:Docs/GameDesign/research/metroidvania_best_practices.md
---

# Conception des ennemis : rôles, comportement unique et lisibilité

## Rôles à répartir par biome

Viser 4 à 6 types d'ennemis par biome, couvrant des rôles complémentaires.

| Rôle | Fonction |
|---|---|
| Fodder | 1 coup, apprend le rythme |
| Ranged | force à bouger |
| Tank / armuré | apprend le timing |
| Flyer | contrôle vertical, pogo |
| Ambusher | observation |
| Élite / mini-boss | examen du biome |
| Piège / tourelle | environnement |

## Un comportement lisible

Chaque ennemi a un seul comportement qui se résume en une phrase (Crawlid, Vengefly, Husk Guard de Hollow Knight). S'il ne se résume pas, simplifier. La variante d'un ennemi = comportement de base + une modification par biome (blindée, volante, projectile, explosive) : elle change la réponse du joueur, pas seulement les PV.

## Lisibilité pixel art des ennemis

Silhouette unique contrastée avec le décor, 3-4 teintes dominantes (le nombre total de couleurs suit la grille par taille : 24-32 px, 8-16 couleurs), forme reconnaissable à 16-32 px, peu de détails animés, la zone qui blesse est la plus claire. Une couleur de danger saturée (orange ou rouge) est réservée et jamais utilisée pour le décor ou les pickups. Deux ennemis ne partagent pas la même silhouette. Le joueur se distingue des ennemis par teinte et saturation.

## Densité et rencontres

1-3 ennemis par salle standard, 3-6 en arène, 0-2 dans les salles de plateforme / précision (plus des hazards), 0 dans les salles de capacité et de sauvegarde ; rencontres composées de rôles complémentaires (tank + flyer, ranged + fodder). Introduction en 3 temps : seul, combiné, en nombre. Les ennemis du biome suivant exigent ou récompensent fortement la capacité récemment acquise (flyer qui exige un pogo, ennemi de plafond qui exige un double saut).

## Placement

Pas d'ennemi sur un saut précis à l'entrée ; point sûr à l'arrivée ; pas d'ambusher sur un saut aveugle sans indice. Les ennemis respawnent à chaque entrée dans une salle (le backtracking reste risqué), avec une difficulté plus haute dans les zones débloquées.

## Élites et mini-boss

Au plus 1 mini-boss et 1 boss par biome ; mini-boss à nom visible, pattern propre, drop notable (upgrade ou raccourci), jamais une capacité obligatoire quand il est optionnel. Il condense la mécanique du biome. Le mini-boss peut garder une salle de capacité.

## Télégraphe

Anticipation de 0,25-0,4 s (attaque normale) et 0,5-0,8 s (gros dégâts), avec animation, son et flash. Un ennemi sans signal est un défaut de conception, pas de difficulté.

## Drops

Monnaie et soin mineurs ; un soin garanti toutes les 3 rencontres environ sans régénération. Les drops ne doivent pas se confondre avec le décor : gemmes décalées du sol pour être distinguées.

## Briefs pour l'art

Un brief d'ennemi précise : rôle, silhouette en 3 mots, trait signature, palette (3-4 teintes dominantes ; nombre total de couleurs selon la grille par taille), animations nécessaires (idle, move, antic, attack, hurt, death) avec timings, taille de canevas, direction de base.
