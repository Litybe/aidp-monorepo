---
type: note
domain: level-design
tags: [room-design, silhouette, variation-moves, elevation, brief]
agents: [planner, executor, reviewer]
status: active
importance: 0.8
updated: 2026-11-24
source: skill:map-room-design
---

# Anatomie d'une salle : taille, silhouette, variation moves et brief

## Une idée, un point focal

Une salle n'existe que si elle a un nœud dans le graphe du monde et un **brief** (rôle, une idée centrale en une phrase, émotion, taille en modules, silhouette en 3 mots, portes, gating, contenu, au moins 2 variation moves, point focal). Pas de brief, pas de peinture. Un point focal visible depuis l'entrée, hors du chemin direct. Jamais 3 salles de même rôle d'affilée.

## Cibles de forme

| Mesure | Cible |
|---|---|
| Taille | selon l'archétype (cf. `room-archetypes-and-recipes`) : 1x1 pour plateforme, capacité, verrou, save, secret ; 2x1 ou plus pour combat, boss ; varier les tailles (coefficient de variation 0,4 ou plus) |
| Niveaux d'élévation | au moins 3 surfaces praticables séparées de 4 cellules ou plus |
| Coins concaves du vide | 6 ou plus |
| Variation moves | au moins 2 |
| Tronçon plat sol/plafond | 24 cellules au plus hors arène/boss (une autre règle indicative : 8 tuiles) |
| Symétrie miroir | 0,85 au plus |
| Remplissage | 25-55 % (moins de 10 % = boîte vide ; plus de 70 % = étouffant) |
| Plateformes solides | 2 cellules d'épaisseur au moins ; pas constants ; jamais en grille régulière |

Proportions cibles dans un monde : environ 40-50 % de salles d'un module, 25 % de couloirs, 15-20 % de salles de 2x2 ou plus, 10 % de micro-salles (save, secret, transit).

## Boîte à outils de variation moves

Pente (escalier de 1 cellule sur 6 de large ou plus), stalactites et stalagmites par groupes de 1-3, alcôve (profondeur 4-6), mezzanine (plateforme épaisse de 2 sur piliers), puits dans le sol, piliers asymétriques, niche secrète, changement de hauteur de plafond de 4 ou plus, surplomb, pont one-way au-dessus d'une fosse.

## Détail et identité

Bords organiques dans la grille de collision : rogner 1 cellule sur 20-30 % du contour, stalactites par 1-3, racines sous plafond, herbe sur l'arête supérieure. Un prop ou une variation tous les 12-16 cellules de sol (impairs, groupés). Identité de région : 1 matière dominante + 1 motif récurrent. Ne jamais copier-coller une salle (similarité de Jaccard 0,8 au plus).

## Boucle de travail

1. Brief. 2. Créer l'espace (une salle copie la taille de sa source, donc partir de gabarits). 3. Blockout : plan ASCII de la masse solide (plafond, sol, silhouette, ouvertures). 4. Passe gameplay (plateformes, gaps, verrou, ennemis, hazards, sauvegarde, items, secrets). 5. Passe détail. 6. Mesurer et regarder : métriques par script, rendu PNG, écrire 3 défauts chiffrés, en corriger un à la fois, 3 itérations au plus par salle puis demander.

## Anti-patterns interdits

Boîte rectangulaire symétrique, sol plus 2 barres flottantes, couloir droit, plateformes en grille, sol et plafond plats, portes toutes au milieu des murs, ouverture de bord sur toute la hauteur, salle vide, ennemis alignés, trop de pics, lave comme obstacle réel, capacité requise non octroyée, salle sans idée.

## Contraintes de caméra

Une salle plus petite que l'écran est impossible ; la caméra est bornée par le rectangle de la salle (zones de verrouillage pour les salles non rectangulaires). Salles secrètes d'un écran de large pour reconnaître l'impasse à l'entrée.
