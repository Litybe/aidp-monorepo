---
type: note
domain: level-design
tags: [ability-gating, backtracking, progression, teach-test-twist]
agents: [planner, executor, reviewer, analyzer]
status: active
importance: 0.85
updated: 2026-11-24
source: skill:map-world-design
---

# Ability gates et backtracking : verrous de capacités qui motivent le retour

## Une capacité doit ouvrir des portes déjà vues

Une capacité n'est justifiée que si elle ouvre au moins 3 passages que le joueur a déjà vus sans pouvoir les franchir. Règles par capacité : **1 salle d'obtention sûre** (0 ennemi, aucune mort possible), au moins **2 verrous vus avant** l'obtention, au moins **1 verrou twist** (combiné à un danger), au moins **1 verrou optionnel de maîtrise** : donc 4 arêtes `requiert` ou plus. Le prochain usage de la capacité est à 3 salles ou moins de son obtention.

## Pattern d'introduction à 4 temps

1. **Enseigner** : salle sûre où la capacité est obtenue et où le seul obstacle visible exige son usage.
2. **Tester** : 1-2 salles à faible risque (chute = retour, pas de mort), même géométrie.
3. **Twist** : combiner avec un danger (ennemi, pointes, timer) ou un second système.
4. **Maîtriser** : gauntlet, boss ou parcours optionnel demandant la technique avancée.

## Géométrie qui exige chaque capacité

| Capacité | Mesure de verrou |
|---|---|
| double saut / hi-jump | hauteur (puits, plateformes hautes, parois) |
| dash | largeur ou obstacle franchissable seulement en dash (jamais un simple trou) |
| wall jump / grimpe | puits verticaux étroits à parois grimpables |
| morph / crawl | conduits bas |
| grapple | gaps avec ancres |
| nage | zones submergées |

Pour chaque verrou, démontrer l'inversion : sans la capacité, marge d'au moins 1,5 cellule au-dessus du maximum physique (coyote inclus) ; avec elle, marge d'au moins 15 %. Exemple (H = 6,7) : verrou de double saut en hauteur de 8,2 (H + 1,5) à environ 11,3 (2H - 15 %). Un gap avec dénivelé montant perd 20-30 % de portée : recalculer la parabole.

## Lisibilité d'un verrou

Le verrou se voit avant sa clé : vitre, trou, plateforme hors de portée, item visible de l'autre côté. Un seul vocabulaire visuel par type (une couleur ou forme = une condition, avec icône en plus de la couleur pour le daltonisme). Au plus 2-3 verrous connus non résolus par région sans indice ; au-delà, marqueurs de carte ou PNJ. Au moins un collectible visible-inatteignable par salle de verrou.

## Ordre des capacités

Mouvement peu coûteux d'abord (saut étendu, dash), puis passage (morph, nage), traversée complexe (grapple, wall jump), enfin combat et environnement. 5 à 8 capacités majeures pour un jeu de 10-15 h ; la capacité d'onboarding (de base) dans les 5 premières minutes après le spawn, la première capacité **majeure** dans les 15-30 premières minutes puis une toutes les 1-2 h ; capacités composables en dernier (une capacité n'en exige pas une autre non encore obtenue pour être apprise). Un verrou = une capacité ; réserver les verrous composés aux zones tardives.

## Backtracking motivant

Le backtracking est payant : chaque retour offre un gain visible. Plafond de 2-3 salles de retour sans nouveauté, trajet de retour de 60-90 s au plus ; au-delà, raccourci ou téléport. Réduire la quantité à retenir (peu de verrous ouverts à la fois), boucler le niveau, faire varier les ennemis au retour. Une salle bloquée jusqu'à une future capacité (Super Metroid, chambre du Ice Beam) empêche le joueur de repartir vers le début. Fast travel entre salles de sauvegarde dès la 2e capacité (réseau activé quand le monde atteint environ 60 % de sa taille).

## Gates hors capacités

Clé ou item, boss ou événement, PNJ ou histoire, connaissance (au moins 2 indices dans le monde), puzzle, habileté. Toute clé non-capacité est dans une région atteignable avant la porte, avec un indice visible. Valider par BFS depuis le spawn.

## Sequence breaking

Tolérer des skips plausibles mais jamais requis ; les marquer à part du chemin garanti. Verrouiller durement ce qui casserait l'histoire (portes de boss).
