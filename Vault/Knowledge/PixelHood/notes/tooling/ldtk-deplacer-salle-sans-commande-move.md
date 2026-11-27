---
type: note
domain: tooling
tags: [ldtk, cli, move-room]
agents: []
status: active
importance: 0.6
updated: 2026-11-24
source: run:20261115-141607-bb28
---
# LDtk : déplacer une salle n'a pas de commande CLI dédiée

## Règle
Le CLI `ldtk.py` n'a pas de commande pour changer worldX/worldY. Pour déplacer une salle : `new-room` (copie complète) puis `remove-room` sur l'original (la suppression de l'original passe par le protocole du skill `ldtk-delete`, cf. `_global/tooling/ldtk-cli-workflow.md`), puis `rename-room` de la copie. Passer par une case tampon libre (ex. (2560,600)) si la cible est occupée.

## Pourquoi
La copie reçoit de nouveaux iid (level, calques, entités). Les références de `Level_1.unity` à ces salles doivent donc être remappées, comme pour un rename (mémoire LDtk rename fileIDs).

## Contrôle
Comparer l'ASCII avant/après et le nombre d'entités ; `ldtk.py validate` doit rester OK. Garder une copie complète du `.ldtk` avant l'opération (la rotation des sauvegardes ne couvre pas toutes les écritures).

## Evidence
- 2026-11-15 run:20261115-141607-bb28: GH-447 (RM-2.1), salles R1_* déplacées sur le plan canon ; les 9 salles déplacées ont de nouveaux iid. Source : rooms/reply.md de run 20261115-141607-bb28.
