---
type: note
domain: mechanics
tags: [locks, entities, items, ldtk, worldflags]
agents: []
status: active
importance: 0.85
updated: 2026-11-24
source: skill:map-create
---

# PixelHood : entités de verrou et objets placés

## Verrous (lock entities)

Chaque verrou du graphe du monde correspond à une entité LDtk instanciée en prefab Unity : FauxMur, MurOs, HaieRonces, AnneauBobinette, PorteEnvers, PorteCrocs, GriffeTriple, ParoiLisse. Chacun porte un `LockId`. Quand le joueur le franchit ou le détruit, l'état est persisté dans `WorldFlags` sous la clé `VERROU:<LockId>` : le `LockId` doit donc être unique dans tout le monde et ne jamais changer après publication, sous peine de réinitialiser la progression.

Règle de placement : un verrou ferme un passage dont la capacité de contournement est connue et unique ; il n'est jamais posé sur un chemin de retour obligatoire sans alternative. `ParoiLisse` empêche le wall grab sur la paroi concernée.

## Objets placés (PlacedItem)

L'entité `PlacedItem` est configurée par l'enum `ItemType`. Les clés réelles côté LDtk sont Dent, Coeur_de_galette et Bobinette (pas `Armor`, `Tooth`) ; une clé inconnue donne un effet `None` et l'objet est désactivé au `Start`. La table ci-dessous reprend les clés du guide d'import et est à confirmer contre l'enum réel :

| ItemType | Effet |
|---|---|
| Gold | 10 or |
| GoldNuggets | 5 or |
| Gem | 50 |
| Green_gem | 100 |
| Ammo | 5 munitions |
| Bow | 25 |
| Meat | soin de 25 % |
| Healing_potion | soin de 50 % |
| Dent, Coeur_de_galette, Bobinette | clés LDtk réelles observées en run (M-22) ; effet à vérifier dans le code |
| Fire_blade | +5 dégâts |
| Vorpal_blade | +10 dégâts |
| Spell | ramassage de DoubleJump |
| Bonefire | feu de camp (point de sauvegarde) |

Conséquences de conception : le `Spell` est une clé de progression, il se place sur le chemin critique avec un accès toujours possible ; les objets d'amélioration (Dent, Coeur_de_galette, Bobinette) et les lames sont des récompenses d'exploration (secrets ou salles latérales) ; les soins se placent avant les passages difficiles, pas dedans ; un `Bonefire` précède chaque combat de boss et ponctue les longs tronçons.

## Autres entités

`PlayerSpawn` (une par salle d'entrée), `BoundsCam`, portes de transition entre salles, ennemis (Dragon, Ghost, MiniBoss, Skelette, WereWorlf, DummyEnemy). Les ennemis au sol suivent la règle U6 (`y_entity = F/2 - 2`).
