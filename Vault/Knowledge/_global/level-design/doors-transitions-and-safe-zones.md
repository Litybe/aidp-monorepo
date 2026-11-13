---
type: note
domain: level-design
tags: [doors, transitions, safe-zone, camera, entrances]
agents: [planner, executor, reviewer, unity-playtester]
status: active
importance: 0.7
updated: 2026-11-11
source: skill:map-room-design
---

# Portes, transitions de salle et zones de sécurité

## Ouvertures de bord

Une ouverture entre deux salles mesure **4 à 8 cellules** de haut (cellules de 8 px), en vis-à-vis exact de la salle voisine (même coordonnée monde, même largeur), jamais sur toute la hauteur libre. Les portes se placent aux extrémités de la salle (haut et bas pour un puits), alignées sur la grille de la carte ; une porte = une direction de carte, pas de portes décalées. Portes au sol ou sur rebords stables, jamais en plein saut. Éviter les portes toutes au milieu des murs.

## Sas de sécurité

Après chaque entrée, un sas de 4 cellules de sol plat sans ennemi ni piège. Aucun ennemi dans l'axe d'une porte (zone sûre de 4-8). Aucun dégât possible dans les premiers 0,5-1 s ni les 2 premières cases après la transition ; ennemis et pièges visibles ou télégraphiés depuis le bord avant d'entrer (la caméra montre au moins un écran devant la porte). Si le joueur arrive d'en haut, afficher le sol ou le danger à l'entrée.

## Transitions

Cible de transition inférieure à 1 s, sans chargement ; une animation de porte est sautable ou de 1,5 s au plus. Le joueur garde son élan à travers une transition quand c'est possible, et la caméra se positionne pour montrer la salle suivante avant toute décision de saut. Pour un puits, l'entrée haute et l'entrée basse sont décalées horizontalement.

## Murs et épaisseur

Murs fermés d'au moins 2 cellules d'épaisseur hors portes ; pas de trou accidentel de plafond ou de sol. La ligne partielle du bas d'un calque (par exemple y = 37 sur 38 lignes) n'est pas utilisable pour du contenu essentiel.

## Code visuel des portes

Même couleur = même condition sur les deux faces ; icône en plus de la couleur ; porte à sens unique indiquée (de l'autre côté : mur ou lumière rouge). Portes de boss : se ferment à l'entrée avec feedback, se rouvrent à la mort du boss. Une porte peut se verrouiller le temps d'un événement scripté.

## Caméra

Bornes de caméra = rectangle de la salle ; zones de verrouillage (CameraZone) pour les salles non rectangulaires. La porte au bord d'un scroll est la plus simple (Super Metroid). Après avoir ajouté une salle, vérifier que la caméra la couvre sinon elle "ne suit plus" le joueur.

## Équité et télégraphes

Danger rapide visible 6 cellules ou plus avant. Piège mortel précédé d'un exemple sûr (introduction, variation, combinaison). Temps de réaction d'au moins 0,3-0,5 s pour un danger rapide. Respawn à moins d'une salle du danger sauf boss.

## Contrôles

Script de métriques : ouvertures de 4-8, alignement avec la salle voisine (FAIL sinon), pas de toute la hauteur. Rendu PNG relu pour la lisibilité. Playtest : traverser chaque porte dans les deux sens, mesurer qu'aucun dégât n'arrive pendant le sas.
