---
type: note
domain: game-design
tags: [abilities, gating, progression, pixelhood]
agents: []
status: active
importance: 0.8
updated: 2026-11-24
source: doc:Docs/MapDesign/research_notes/progression_pacing.md
---

# PixelHood : capacités, verrous et progression

## Capacités disponibles

Trois capacités de mouvement portent la progression : DoubleJump (obtenu par l'objet `Spell`), Dash et WallGrab (plus Transformation si elle est branchée). Chacune ouvre une famille de verrous définie par les métriques de saut du joueur.

| Capacité | Ouvre |
|---|---|
| DoubleJump | verrous en hauteur : parois et plateformes hautes de 8.2 à environ 11 cellules (pas de gap horizontal de 9) |
| Dash | gaps de 14.7 à 16 cellules sans appui, passages gardés par des obstacles à traverser en vitesse (jamais un simple trou franchissable au saut) |
| WallGrab | puits verticaux avec parois grimpables (sans `ParoiLisse`, qui bloque le grab), wall jump environ 9.6 |

## Ordre et rythme

1. Zone de départ sans verrou de capacité : apprendre course et saut.
2. Première capacité obtenue tôt, avec un verrou visible avant de la posséder (le joueur voit ce qu'il ne peut pas encore faire).
3. Chaque capacité ouvre au moins un raccourci vers une zone connue (retour récompensé).
4. Boss de région : après une sauvegarde, avec accès à une capacité nouvelle ou à un soin.
5. Combinaisons (saut + dash environ 19) uniquement pour secrets et défis optionnels.

## Verrous non liés à une capacité

Les verrous matériels (FauxMur, MurOs, HaieRonces, AnneauBobinette, PorteEnvers, PorteCrocs, GriffeTriple) servent à mettre en scène des clés et des routes alternatives ; leur état persiste par `VERROU:<LockId>`. Éviter qu'un seul verrou bloque l'unique chemin vers la capacité suivante sans indice.

## Contrôles de validité

Le graphe du monde doit rester solvable en n'ayant que les capacités déjà obtenues à chaque étape ; aucune salle ne peut piéger le joueur sans sortie possible (soft-lock) : vérifier le retour après chaque ajout de verrou.
