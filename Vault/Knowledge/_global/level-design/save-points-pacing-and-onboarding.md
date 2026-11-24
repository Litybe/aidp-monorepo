---
type: note
domain: level-design
tags: [save-points, pacing, onboarding, difficulty, collectibles]
agents: [planner, executor, reviewer, analyzer]
status: active
importance: 0.75
updated: 2026-11-24
source: skill:map-world-design
---

# Sauvegardes, rythme de progression, onboarding et collectibles

## Sauvegardes (save rooms, bancs, feux de camp)

| Règle | Valeur |
|---|---|
| Fréquence | environ 1 pour 6-10 salles ; au moins 1 par région |
| Avant un boss | à 1-2 salles au plus (course de retour de 30 s visée, 45 s maximum) |
| Intervalle de contenu mortel | jamais plus de 10 salles ou environ 6-8 min sans sauvegarde |
| Par sections difficiles | checkpoint avant toute séquence de plus de 2 minutes à risque |
| Contenu | 0 ennemi, soin gratuit, respawn à la dernière sauvegarde |
| Placement | près des défis (puits de wall jump) et des boss, 1 près du hub |

Le coût de mort est borné (perdre du temps ou de la monnaie récupérable, jamais la progression de carte). Jamais plus de 3 salles sans moyen de récupération pour un joueur à faible PV.

## Les 10-15 premières minutes

Zone sans mort, contrôle total, capacité de base testée en 1-2 salles, premier ennemi isolé (1 type, 1 à la fois), premier verrou visible, première sauvegarde avant environ 4 min, première vue d'ensemble avant la minute 10, capacité d'onboarding (de base) en 5 min au plus après le spawn ; la première capacité majeure vient dans les 15-30 min. La zone atteignable sans capacité compte au moins 3 salles dont la première capacité et une sauvegarde. Onboarding par le level design, pas par le texte : une chose par salle, tutoriel non bloquant, rappel seulement après 3 échecs.

## Courbe de difficulté

En dents de scie : elle monte dans une région, retombe d'un cran à l'entrée de la suivante pour apprendre les nouveaux ennemis, avec un pic au boss et une détente à la sauvegarde. Structure en 3 actes : Acte I (0-25 %) zone de départ, 2-3 premières capacités, premier boss à 25-35 min ; Acte II (25-70 %) 3-4 biomes ouverts en parallèle, capacités majeures espacées de 1-2 h, au plus 1 mini-boss et 1 boss par biome ; Acte III (70-100 %) zone finale et retours accélérés avec fast travel.

## Espacement des upgrades

Capacité majeure toutes les 8-15 salles, soit une toutes les 1-2 h ; upgrade mineur (PV, mana) toutes les 3-6 salles sur le chemin principal ; boss toutes les 25-40 min. Pourcentage de carte débloqué par capacité majeure : 5-15 %. Estimations à calibrer en playtest.

## Collectibles

Distribution : environ 50-60 % sur le chemin à faible risque, 25-35 % en détour (habileté ou capacité), 10-15 % secrets. Secret environ 1 pour 8-12 salles. Plus un item est puissant, plus son accès demande et plus l'échec coûte. Upgrades de PV en paquets uniformes (par exemple 4 morceaux = 1 réservoir) pour lisser la puissance. Au moins 1 collectible visible-inatteignable par salle de verrou.

## Carte en jeu

Salles visitées, portes verrouillées colorées dès qu'elles sont vues, sauvegardes, marqueurs posés par le joueur (6 ou plus), sorties non visitées comme bords ouverts ; ne jamais révéler les secrets. Toutes les salles sont des multiples d'une cellule de carte. La carte de zone est obtenable sans péage bloquant.

## Aides au joueur

Indice doux si aucun progrès depuis 15-20 min (PNJ, marqueur optionnel). Options d'assistance de type Celeste (invincibilité, vitesse, dash infini) présentées comme des choix. Playtests : relever les points de mort, de perte et de fuite.
