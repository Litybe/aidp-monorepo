---
type: note
domain: pixel-art
tags: [tileset, parallax, props, variation, seamless]
agents: [pixel-art-director, pixel-artist, pixel-reviewer]
status: active
importance: 0.65
updated: 2026-11-24
source: skill:pixel-tileset
---

# Tuiles, variation, props et parallaxe : éviter l'effet grille

## Éviter l'effet grille

L'effet grille apparaît quand une tuile ou un motif contrasté se répète de façon visible. Moyens de le casser :

- 2-4 variantes du centre et du bord supérieur (fissure, caillou, touffe, brique cassée), placées à la main dans la carte de test.
- Éléments rares : au plus 1 tuile sur 6-10.
- Éléments qui **chevauchent** la grille (racines, lianes, gros rochers 2x2) : ils cassent l'alignement.
- Matière en clusters de tailles variées, pas de bruit pixel par pixel ; valeur moyenne homogène.
- Jugement : répétition visible sur 4x4 tuiles = problème.

## Raccord sans tilemap (texture répétable)

Pour une texture seule (fond, sol top-down), la dernière colonne doit raccorder la colonne 0 et la dernière rangée la rangée 0. Méthode : agrandir le canevas, copier la tuile aux 4 origines, `preview`, corriger les coutures, revenir à la taille d'une tuile.

## Plans et lisibilité de jeu

Le premier plan jouable est contrasté et saturé ; le décor de fond est désaturé, moins contrasté et **sans contour**. Le joueur doit toujours se détacher. En side-view, la surface du dessus est la plus claire (herbe, neige, mousse en cap) et les faces deviennent plus sombres vers le bas. Une surface jouable doit se lire immédiatement.

## Props et décor

Les props (caisses, tonneaux, plantes, lampes) sont des sprites séparés ou des tuiles 1x1 / 2x2, avec la même lumière, un contour s'ils sont interactifs, aucun contour s'ils sont purement décoratifs. Un prop de 2 tuiles mesure 32 px pour une grille de 16 px. Densité de décor indicative : un prop ou une variation tous les 12-16 cellules de sol.

## Parallaxe

- 3 à 6 plans ; plus un plan est lointain, moins il est saturé, plus sa teinte tire vers la couleur du ciel, moins il a de contraste et de détail.
- Motifs de boucle longs (au moins 1-2 écrans) avec un repère visuel pour casser la répétition.
- Chaque plan est un fichier distinct avec la même palette ; `no_background` pour les plans avant.

## Tuiles animées

Eau et lave : 3-6 frames de 120-200 ms en boucle. L'eau ondule par déplacement de reflets de 1 px, pas par redessin complet. Un défilement torique (décalage qui boucle sur la tuile) garde chaque frame parfaitement raccordée ; le nombre de frames idéal est la taille de tuile divisée par le décalage par frame. Un cycle de palette convient à la lave. Feu, torches et flammes ne sont pas des tuiles d'eau/lave : 4-8 frames de 60-80 ms, voir fx-animation-recipes. Pour un tileset Wang entier, animer seulement la tuile pleine et laisser les transitions fixes, ou superposer une couche d'écume animée.

## Export

Grille pure sans padding ; noter le nombre de colonnes. Garder la carte de test (`preview` sauvegardé) comme démonstration. Checklist : taille respectée, lumière cohérente avec les personnages, fond nettement moins contrasté que le premier plan.
