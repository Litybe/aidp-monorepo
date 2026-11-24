---
type: note
domain: level-design
tags: [loops, shortcuts, dead-ends, hub, fast-travel]
agents: [planner, executor, reviewer, analyzer]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:map-world-design
---

# Boucles, raccourcis, impasses et hubs

## Boucles (loops)

Fermer une boucle dès qu'on franchit un verrou : la sortie retombe sur une salle déjà connue. Un raccourci unidirectionnel (porte qui s'ouvre côté sortie, ascenseur, éboulement) boucle le trajet. Exigence : au moins 1 boucle par région de 6 salles ou plus (m - n + 1 >= 1). Les boucles évitent l'arbre pur et varient le backtracking. Chaque région a au moins 2 liens vers d'autres régions (hors hub).

## Raccourcis

Au moins un raccourci par segment long (plus de 8 salles) entre une sauvegarde et le boss ou la zone suivante, qui coupe 40 % ou plus du trajet retour. Il s'ouvre depuis l'**autre côté**, jamais à l'aller. Il doit être annoncé : porte à sens unique lisible, ascenseur, rebord. Un sens unique ne mène jamais à un cul-de-sac sans sortie.

## Impasses et récompenses

Toute impasse (degré 1) contient une récompense : objet, amélioration, capacité, lore, raccourci, sauvegarde ou boss. Une branche sans récompense visible doit au moins avoir un indice de récompense. Pas de couloir de plus de 20 s de traversée sans événement. Au plus 25 % de récompenses mineures. Chemin critique de 40 % des salles au plus ; le reste = secrets, optionnels, raccourcis.

## Hubs

Un hub central de degré 3-4 (3-5 branches radiales, une par biome) sert de retour rapide. Un hub de sauvegarde a deux sorties au moins, un sol plat de 12 cellules ou plus et un plafond haut. Les régions périphériques sont désenclavées par du voyage rapide (trams, téléporteurs) par du fast travel entre salles de sauvegarde, disponible dès la 2e capacité et étendu à tout le réseau quand le monde atteint environ 60 % de sa taille.

## Chaînes et rythme de salles

Aucune chaîne de plus de 3 salles de degré 2 vides. Jamais 3 salles de même rôle ou de même silhouette d'affilée. Alterner calme et dense (environ 50 % d'espace de respiration). La plus longue marche sans contenu nouveau fait 3 salles au plus (60-90 s). Ratio de salles revisitées sur le chemin critique : 0,3-0,6, jamais plus de 0,8.

## Impasse de boss et sas

Le boss est en impasse ou en fin de branche, jamais un passage obligé entre deux hubs. Avant le boss, une sauvegarde à 1-2 salles au plus. Sas visuel entre régions : la dernière salle reprend la matière de la suivante.

## Verrous mous et raccourcis

Les verrous mous autorisent le sequence break et servent la fin de partie. Les raccourcis débloqués par une capacité peuvent aussi être des "capacités de confort" (mobilité) qui n'ouvrent pas de gate obligatoire mais des raccourcis et secrets, pour réduire la linéarité.

## Vérification

Le validateur de graphe contrôle les boucles, raccourcis, impasses vides et chaînes ; un joueur relit le graphe pour juger le plaisir (où va-t-on après chaque capacité, où revient-on). Un playtest relève où les joueurs se perdent ou quittent.
