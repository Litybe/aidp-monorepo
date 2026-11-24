---
type: note
domain: game-design
tags: [boss, phases, arena, telegraph, mirror-boss]
agents: [planner, analyzer, reviewer]
status: active
importance: 0.7
updated: 2026-11-24
source: doc:Docs/GameDesign/research/metroidvania_best_practices.md
---

# Conception d'un boss : structure, phases, arène et récompense

## Structure

Un boss a une intro lisible (cadrage, nom visible), 2 à 3 phases, une fenêtre de punition claire et une récompense (capacité ou clé). Il comporte 3 à 5 attaques distinctes ; **1 pattern = 1 réponse** du joueur (saut, dash, rester sous, frapper). Rythme lent au début, combos plus serrés en phase 2.

## Phases

La transition de phase est visible (animation, invulnérabilité brève, couleur ou musique) et change le **pattern**, pas seulement la vitesse. Une seule attaque "ultime" au plus par phase.

## Télégraphes

Plus longs que ceux des ennemis : 0,5-1 s. Attaques de zone annoncées au sol (ligne ou ombre). Pas de dégâts sans signal.

## Cohérence avec la progression

Le boss est faisable avec les capacités du moment et idéalement force l'usage de la nouvelle capacité (Kraid/Ridley, Mantis Lords). Un boss qui enseigne : premier combat sur une mécanique simple liée à la capacité, second combat ou salle suivante en remix. Boss miroir / double maléfique (Badeline, Dark Samus) : copie les capacités du joueur ; seulement des capacités déjà acquises, 1 faiblesse (cooldown, fenêtre après dash), combat tardif.

## Arène

| Critère | Valeur |
|---|---|
| Largeur | au moins 2 modules d'écran (1,5-3 fois la largeur d'écran) |
| Sol | lisible ; 1-2 plateformes au plus ; aucun hazard caché |
| Murs | seulement si le wall-jump a été testé |
| Entrée | porte qui se ferme avec feedback |
| Sortie | se rouvre à la mort du boss avec la récompense |
| Sauvegarde | à 1-2 salles au plus ; course de retour de 30 s visée, 45 s maximum |

Le boss est en impasse ou en fin de branche. Raccourci vers le boss après une défaite. Musique et ambiance dédiées ; silence et son d'avertissement avant le boss.

## Réessai

Retour au combat en 30 s ou moins, boss entièrement réinitialisé, pas de perte lourde (monnaie récupérable). Le coût de mort doit rester proportionnel à la difficulté.

## Mini-boss optionnel

Condensé de la mécanique du biome ; donne un raccourci ou un upgrade, jamais une capacité obligatoire. Au plus 1 mini-boss et 1 boss par biome.

## Briefs et animations

Un boss est un multiple du format de personnage (2x ou 3x) avec la même densité de détail par pixel. Ses animations : intro, idle, une par attaque (anticipation tenue 0,5-1 s), hurt, transition de phase, mort. Le smear d'une attaque lourde peut faire 2-3 frames. L'impact est tenu 300 ms. (La table marteau, anticipation 250 ms, est celle du joueur et ne s'applique pas à l'anticipation d'un boss.)

## Vérification

Playtest : où le joueur meurt, combien d'essais, si chaque pattern est compris sans texte. Contrôler que l'arène reste lisible (contraste plateformes/fond) et que la caméra cadre tout le boss.
