---
type: note
domain: pixel-art
tags: [silhouette, readability, value-contrast, focal-point]
agents: [pixel-art-director, pixel-artist, pixel-reviewer]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:pixel-art
---

# Lisibilité, silhouette et hiérarchie visuelle

## Test de silhouette

Le test de silhouette consiste à remplir le sprite d'une seule couleur : l'entité doit rester reconnaissable (pose, arme, oreilles, cape). On prévoit des **trous négatifs** (entre bras et corps, entre les jambes) pour lire la pose. Une silhouette molle (pose illisible en aplat) se corrige en ouvrant les formes et en exagérant.

## Exagérer ce qui identifie

Ce qui identifie l'entité (tête, mains, armes, yeux, trait signature) est plus gros que réaliste et mesure au moins 2 px. Le trait signature (chapeau pointu, oeil unique, écharpe rouge) fait 2-3 px et porte le contraste le plus fort. Deux ennemis différents ne partagent jamais la même silhouette : on change la forme, pas seulement la couleur.

## Valeur avant teinte

Le contraste de valeur est plus important que le contraste de teinte. Test : desaturer une copie (`color_adjust saturation:-100`) ; les masses doivent rester distinctes en niveaux de gris. Le sujet se détache de son fond de jeu : vérifier avec un aperçu sur la couleur du décor.

## Point focal et hiérarchie

- Le **point focal** est la zone la plus contrastée : visage, arme, point faible. Le reste est plus calme.
- Hiérarchie du jeu : joueur > ennemis > objets interactifs > décor. Saturation et contraste décroissent dans cet ordre.
- Le joueur se distingue des ennemis par la teinte dominante et la saturation.
- Une couleur de danger saturée (orange/rouge) est réservée au gameplay : jamais pour du décor ou des pickups.
- Une saturation partout fait que "tout crie, rien ne ressort" : désaturer le secondaire.

## Lecture à l'échelle réelle

À scale 1-2 sur le fond de jeu, on doit comprendre quoi, dans quelle direction l'entité regarde, où est l'arme ou le danger. À 16 px les yeux font 1 px (ou 1x2) sans blanc ; à 32 px, 2x2 avec reflet possible. Les yeux se placent à mi-hauteur de la tête ou plus bas (style mignon), écartés d'un oeil.

## Face et symétrie

Un portrait de face part de la symétrie puis la casse (lumière, mèche, accessoire), sinon il est raide. En side-view, le regard est vers la droite et la gauche s'obtient par flip dans le moteur ; la jambe et le bras arrière sont plus sombres d'un ton pour la profondeur.

## Contrôles de revue

Critère "Lisibilité" vaut 5 quand l'entité est identifiable instantanément à 1-2x : silhouette en aplat, trous négatifs, point focal. Critère "Couleur" : palette respectée, valeurs séparées, nombre de couleurs dans la plage de la taille (16 px au plus 8 ; 24-32 px 8-16 ; 48-64 px au plus 24), pas de quasi-doublons.
