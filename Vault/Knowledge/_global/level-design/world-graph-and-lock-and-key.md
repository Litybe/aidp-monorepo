---
type: note
domain: level-design
tags: [world-graph, lock-and-key, metroidvania, validation]
agents: [planner, executor, reviewer, analyzer]
status: active
importance: 0.85
updated: 2026-11-11
source: skill:map-world-design
---

# Le monde comme graphe : nœuds, arêtes, verrous et clés

## Principe

Un monde metroidvania se conçoit comme un **multigraphe orienté** : salles = nœuds, passages = arêtes, exigences = capacités permanentes ou jetons comptés (Mawhorter et al.). La solvabilité se calcule sur ce graphe, elle ne se déclare pas. On écrit le graphe (JSON source de vérité), on le valide par script, **puis seulement** on dessine les salles. Règle : graphe d'abord, géométrie ensuite ; pas de salle sans nœud ni de nœud sans salle.

## Format du graphe

- `noeuds[]` : `id` (`R<n>_<nn>_<role>`), `region`, `role` (hub, transit, combat, plateforme, puzzle, gate, reward, save, boss, secret, shop), `taille` (en modules), `octroie` (capacités obtenues), `contenu`, `boss_final`, `fin`.
- `aretes[]` : `de`, `vers`, `porte`, `lock` (`none|soft|hard`), `requiert` (capacités), `one_way`, `vu_depuis` (salles du chemin libre d'où le verrou est visible avant d'avoir la capacité).
- `raccourcis[]` : `de`, `vers`, `ouvre_depuis`, `one_way`. Un raccourci s'ouvre depuis l'aval, jamais depuis l'amont.
- Une arête est bidirectionnelle sauf `one_way: true`.

## Mission d'abord, espace ensuite

Verrous durs (clé, capacité : voie prévue) versus verrous mous (ennemi, saut précis, connaissance : contournables). Une clé peut ouvrir plusieurs verrous, un nœud peut être clé et verrou. Au plus 60 % des verrous par capacités ; mélanger clés, boss ou événement, interrupteur, connaissance. 10 à 30 % de verrous mous.

## Structure du monde

| Règle | Valeur |
|---|---|
| Régions | 3-4 d'identité distincte (biome, palette, ennemi dominant) |
| Salles | 6-12 par région en v1 ; monde cible 20-36 salles |
| Hub principal | degré 3-4 (jusqu'à 6 si 5 régions ou plus) ; majorité des salles à degré 2-4 ; au plus 10 % à degré 4 ou plus |
| Chaîne de salles de degré 2 vides | au plus 3 |
| Boucle | au moins 1 par région de 6 salles ou plus (nombre cyclomatique m - n + 1 >= 1) |
| Raccourci | au moins 1, coupant 40 % ou plus du trajet retour |
| Impasse (degré 1) | contient une récompense ; au plus 25 % de récompenses mineures |
| Boss | en impasse ou fin de branche, jamais un passage obligé entre deux hubs |

Ossature type : départ, hub de degré 3 ou plus, régions ordonnées par difficulté mais partiellement accessibles dans le désordre, région terminale de degré 1. Sas visuel entre deux régions : la dernière salle préfigure la suivante.

## Validation par script

Un validateur parcourt le graphe avec un ensemble de capacités croissant (BFS depuis le départ) et vérifie : atteignabilité de toutes les salles, 0 softlock (tout sens unique mène à une sortie), 0 impasse vide, chaîne de degré 2 inférieure à 4, boucle par grande région, raccourci, ratio de sauvegardes, nombre de verrous vus avant chaque capacité. Corriger le **graphe**, pas le script. Chaque WARN restant s'explique dans le livrable. Éviter la dépendance cyclique (clé derrière la porte dont elle est la clé).

## Pièges

Écrire le graphe pour "faire passer" le script : il vérifie la logique, pas le plaisir ; relire en joueur (où va-t-on après chaque capacité, où revient-on, qu'y gagne-t-on). Oublier `vu_depuis` donne 0 verrou vu. Ne pas inventer de capacité ni d'ennemi hors de ce que le jeu sait faire.

## Taille et sources

Prototype de 12-14 salles, 3 capacités, 1 boss ; échelle commerciale 60 salles ou plus. Les seuils ci-dessus sont des heuristiques à calibrer en playtest, appuyées par Super Metroid, Hollow Knight, Dead Cells (graphe de concept par biome, salles faites main, population posée en dernier).
