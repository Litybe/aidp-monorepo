---
type: note
domain: game-design
tags: [abilities, progression, upgrades, rhythm, metroidvania]
agents: [planner, analyzer, reviewer]
status: active
importance: 0.75
updated: 2026-11-24
source: doc:Docs/GameDesign/research/metroidvania_best_practices.md
---

# Ensemble de capacités et rythme de déblocage

## Combien de capacités

5 à 8 capacités majeures de mouvement pour un jeu de 10-15 h (double saut, dash, wall-jump ou grimpe, pogo, grappin, nage, planer) : Hollow Knight environ 6, Ori environ 8, Dread environ 10. Moins donne un monde plat, plus donne de la redondance. Un prototype tient en 3 capacités et 1 boss.

## Espacement (hourglass)

Une capacité majeure toutes les environ 1-2 h ; la capacité d'onboarding (de base) dans les 5 premières minutes après le spawn, la première capacité majeure dans les 15-30 premières minutes ; les dernières rapprochées en endgame (dense au début, espacé au milieu, serré à la fin). Par salles : capacité majeure toutes les 8-15 salles, upgrade mineur toutes les 3-6 salles.

## Ce que doit faire une capacité

(a) ouvrir au moins 3 passages déjà vus, (b) changer une règle de combat ou d'esquive, (c) monter en complexité (simple, puis combinée aux précédentes). Mouvement = ouvre le monde (verrous durs) ; combat = profondeur et builds (verrous mous). Les mêler : dash = esquive et traversée, pogo = plateforme et attaque. Un verrou = une capacité ; verrous composés réservés aux zones tardives.

## Ordre d'enseignement

Introduction isolée, test à risque minimal, variation, combinaison, maîtrise (boss ou gauntlet). Boucle d'apprentissage de Mark Brown / Nintendo. La première utilisation est obligatoire et sûre (salle de test sans punition), la suivante avec risque (hazards).

## Moveset type Celeste

Débloquer le dash avant le double saut ; le dash se recharge au sol pour garder les puzzles lisibles ; la grimpe coûte de l'endurance pour garder le tempo.

## Upgrades quantitatifs

PV, mana, dégâts : via secrets et mini-boss, jamais obligatoires (fragments de masque, réservoirs). Paquets uniformes (4 morceaux = 1 réservoir). Un nouvel outil de combat par biome au plus, sinon l'arbre de compétences devient un menu. Une upgrade majeure toutes les environ 15-25 min de jeu ; une achetable par région.

## Capacités de confort

Des capacités optionnelles de mobilité qui n'ouvrent pas de verrou obligatoire mais des raccourcis et secrets réduisent la linéarité. Silksong : le choix de destination n'est pas dicté par les power-ups ; Ori : sequence breaks conservés volontairement.

## Interactions ennemis / capacités

Les ennemis du biome suivant exigent ou récompensent la capacité récente (flyer à pogo, ennemi de plafond à double saut).

## Mise en pratique

Lister chaque capacité avec : mesure de verrou associée (hauteur, largeur, passage), salle d'obtention, verrous vus avant, twist, test de maîtrise, ennemi qui la sollicite. Faire valider par le graphe du monde.
