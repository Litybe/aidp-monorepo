---
type: note
domain: level-design
tags: [secrets, visual-language, foreshadowing, breakable-walls, readability]
agents: [planner, executor, reviewer]
status: active
importance: 0.65
updated: 2026-11-11
source: doc:Docs/MapDesign/research_notes/ergonomics_readability.md
---

# Secrets, langage visuel des obstacles et lisibilité du chemin

## Montrer l'obstacle avant la capacité

Super Metroid sert de référence : l'obstacle est vu avant la capacité qui l'ouvre (porte verrouillée visible, mur fragile visible mais hors de portée), ce qui crée un objectif mémorisé. Tout verrou est vu au moins une fois avant la capacité. Les ennemis servent aussi d'indices (un ennemi volant devient plus tard une plateforme).

## Un vocabulaire par verrou

Une couleur ou une forme de porte = une condition (une capacité ou arme), jamais réutilisée pour deux conditions. Ajouter une icône pour le daltonisme. Les murs cassables partagent un seul langage dans tout le jeu (une teinte ou fissure par type de mur), avec confirmation au premier coup (flash, son, poussière), même s'il ne casse pas.

## Secrets

- Au moins **2 indices** parmi : contour ou texture différent, silhouette incohérente (sol "déconnecté", alcôve, mur plus épais que la normale), dépassement de la salle voisine, ennemi ou objet qui y mène, léger son ou particule au contact, objet visible derrière une vitre.
- Jamais de progression derrière un secret non indicé ; les secrets purement optionnels peuvent n'avoir qu'un indice.
- Densité : environ 1 secret pour 8-12 salles ; récompense proportionnelle à l'effort (upgrade, lore, raccourci).
- Une tuile de mur cassable est toujours distincte de la tuile solide normale.
- Secrets d'un écran de large pour qu'on reconnaisse l'impasse à l'entrée ; hors de l'axe de progression, souvent dans une direction différente du chemin principal.
- Éviter la frustration de taper tous les murs : secrets mal distribués et outils spécifiques mal vus.

## Sens uniques

Un one-way est toujours annoncé par une chute ou une porte unidirectionnelle lisible (rebord, shutter, plateforme à sens unique), et ne mène jamais à un cul-de-sac sans sortie ; prévoir une sortie ou un warp avant le point de non-retour si la zone est large.

## Lisibilité des plans

- Plateformes et collision sur une bande de luminosité et saturation distincte du décor (une marche visible en noir et blanc) ; le décor ne porte jamais de bord net imitant du sol.
- Tout solide jouable a un contour de valeur clair ; un décor traversable n'a pas de contour ni d'ombre identique.
- Dangers : saturation distincte du fond, jamais camouflés sauf secret explicite.
- Parallaxe : couches de fond à contraste réduit ; le plan de jeu reste la zone de plus fort contraste.
- Chemin critique contigu : lumière et contraste plus forts, props orientés ; branches optionnelles plus sombres ou désaturées.
- Code couleur de la carte : sauvegardes en rouge, warps en jaune ou bleu, couleurs fixes.

## Foreshadowing

Une salle d'une zone voisine partage l'identité visuelle de la zone suivante (pré-annonce). Un landmark distinct (statue) aide à construire une carte mentale. Un cartographe (PNJ) se repère par un fredonnement audible quelques salles avant.

## Hitbox

Hitbox joueur un peu plus petite que le sprite, hitbox de dégâts ennemie légèrement indulgente : pratique courante pour la lisibilité équitable.
