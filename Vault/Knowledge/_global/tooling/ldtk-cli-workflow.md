---
type: note
domain: tooling
tags: [ldtk, cli, workflow, safety, intgrid]
agents: [executor, planner, reviewer, analyzer]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:ldtk
---

# LDtk : travailler une map par la CLI en sécurité

## Principe

LDtk est un éditeur de niveaux 2D dont le fichier `.ldtk` est un JSON. Le skill `ldtk` offre une CLI qui lit et écrit ce JSON sans ouvrir l'éditeur : inspection, rendu, peinture de collisions, création de salles, entités, enums. Règle d'or : lire avant d'écrire, simuler avant d'appliquer, sauvegarder avant toute opération destructive.

## Commandes

| Commande | Rôle |
|---|---|
| `summary` | liste des levels, tailles, layers, nombre d'entités |
| `show` | contenu d'un level en ASCII (IntGrid, entités) |
| `render` | rendu PNG d'un level ou du monde pour contrôle visuel |
| `paint` | peindre des rectangles, lignes, cellules d'IntGrid (valeur 0 = effacer) |
| `new-room` | créer un level avec dimensions, champs et layers conformes aux autres |
| `remove-room`, `rename-room` | supprimer (protocole `ldtk-delete` obligatoire) ou renommer un level ; renommer ou copier change les iid, donc les fileIDs Unity à remapper (cf. note PixelHood sur le déplacement de salle) |
| `entity` | ajouter, déplacer, modifier ou supprimer une instance d'entité |
| `enum`, `entity-def` | créer ou importer des enums, des définitions d'entité et leurs champs |
| `validate` | cohérence structurelle (uid uniques, références, bornes) |
| `backup` | copie horodatée du fichier, et restauration |

## Règles de sécurité

1. **Fermer LDtk** avant toute écriture CLI : l'éditeur garde le fichier en mémoire et l'écrase à la sauvegarde suivante, la perte de la modification CLI est silencieuse.
2. `backup` avant toute série de modifications ; une suppression (level, entité, définition, champ, enum, valeur d'enum) passe par le protocole de suppression du skill `ldtk-delete`, jamais par une édition JSON à la main.
3. Utiliser `--dry-run` quand il existe : relire le diff annoncé, puis appliquer.
4. Après `paint`, `render` puis `show` pour vérifier ; ne jamais conclure sur la seule sortie de la commande.
5. Une salle neuve se crée avec `new-room`, pas par copie de JSON : uid et iid doivent rester uniques.
6. Les champs de level (`RoomType`, `Biome`, ...) et les enums doivent exister avant d'être référencés.

## Les auto-layers

La CLI écrit l'IntGrid (`intGridCsv`), pas les tuiles d'affichage dérivées. Les `autoLayerTiles` sont recalculés par LDtk à l'ouverture : ouvrir le fichier dans l'éditeur et enregistrer (Ctrl+S) pour régénérer le rendu des règles automatiques. Tant que ce n'est pas fait, un level peint par CLI peut apparaître vide dans Unity même si ses collisions sont bonnes.

## Séquence type pour une salle

1. `summary` puis `show` d'une salle voisine pour reprendre taille et conventions.
2. `backup`.
3. `new-room` avec nom, taille, champs.
4. `paint` des collisions par blocs ; entités par `entity`.
5. `render` PNG, contrôle visuel et des métriques de saut.
6. `validate`, puis ouvrir LDtk, Ctrl+S, fermer.

## Pièges

- Peindre une valeur d'IntGrid non définie dans le layer : refus ou cellule ignorée.
- Positions d'entité en pixels du level, pas en cellules : convertir avec la taille de grille du layer (voir note du format).
- Un enum modifié change les valeurs acceptées par les champs existants ; recontrôler avec `validate`.
- Ne pas lancer deux écritures CLI en parallèle sur le même fichier.
