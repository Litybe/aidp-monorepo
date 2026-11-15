# Grille « prêt pour haiku »

À passer avant de montrer le ticket. Chaque case non cochée est un endroit où un modèle léger ou un
agent du daemon aidp devinera.

Route `pixelart`, `map` ou `doc` : la section de la route, « Périmètre » et « Forme » ; dans
« Critères et tests », seulement les deux premières cases. Route `dev` : tout sauf ces trois sections.

## Précision
- [ ] Chaque fichier a son chemin complet et son statut ; chaque fichier `modifié` existe dans le dépôt.
- [ ] Chaque nouveau type est rangé selon les conventions du projet (`unity-csharp-dev`, `unity-shader-hlsl`).
- [ ] Chaque méthode publique nouvelle ou changée a sa signature.
- [ ] Chaque valeur réglable a un type, un défaut, une unité ou des bornes, et un emplacement.
- [ ] Aucun mot flou : « etc. », « rapide », « un peu », « gérer », « améliorer », « si besoin », « par exemple » sans liste fermée.
- [ ] Les règles de comportement couvrent les limites (0, max, valeur négative, absence de référence) et les erreurs.

## Critères et tests
- [ ] Chaque CA est observable : un test ou une mesure peut dire oui ou non.
- [ ] Chaque CA est couvert par au moins un T ; chaque T cite les CA qu'il couvre.
- [ ] Chaque T a un nom de test (ou une scène et des étapes), des données d'entrée et un résultat chiffré.
- [ ] Les tests EditMode visent les services et la logique C# pur ; PlayMode seulement pour frames, physique, coroutines ; le ressenti porte `needs-feel-check`.
- [ ] Bug : un T reproduit le bug.
- [ ] Chaque CA s'affirme par sonde dans l'arène (`<sonde>.<champ> <op> <valeur>`), sauf `needs-feel-check`, jamais via un `Level_*`.
- [ ] Chaque sonde ou commande est existante ou listée dans « Fichiers » et « Observabilité ».

## Pixel art
- [ ] « Format » donne un type d'asset de la liste, la vue, le canevas et la palette.
- [ ] Aucune méthode, grille de pixels, liste de couleurs ou demande de dessin à la main.
- [ ] Assets, états et variantes tiennent dans 10 générations Pixellab.
- [ ] Un asset principal, nommé en premier dans le titre.
- [ ] Canevas, frames, ms par tag, boucle, états, variantes et fichiers livrés sont chiffrés ou nommés.
- [ ] Chaque CA se mesure avec un outil nommé (`sprite_inspect`, `tag_list`, `lint`, `anim_audit`, `unity_validate`) ou un contrôle visuel précis.
- [ ] Les notes de canon et les assets à égaler sont cités avec leur chemin.

## Map
- [ ] Chaque salle a son identifiant, son rôle, sa région, sa taille en modules, sa capacité requise, ses ennemis et ses portes.
- [ ] Les faits de canon sont cités avec leur source.
- [ ] Le ticket ne demande aucun calque, valeur IntGrid ou enum absent du `.ldtk`.
- [ ] Chaque CA se prouve par script (`validate_graph.py`, `room_metrics.py`, `ldtk.py validate`) ou par une traversée.
- [ ] Chaque traversée a sa porte d'entrée, ses capacités et son arrivée, avec les sondes et commandes de playtest existantes.

## Doc
- [ ] Chaque document est listé avec son chemin, son statut et son changement.
- [ ] Les faits de canon sont cités avec leur source, et le document propriétaire est nommé.
- [ ] Chaque CA se prouve par un fichier et une ligne.
- [ ] Une proposition qui change le canon est marquée `[proposition hors canon]`.

## Périmètre
- [ ] « Hors périmètre » nomme ce qui est tentant mais exclu.
- [ ] Le ticket tient dans une PR (~400 lignes, 8 fichiers tests compris, 10 `CA`) ; sinon découpé.
- [ ] Les actions dans l'éditeur sont listées, avec chemin d'asset, GameObject, composant et champ.
- [ ] Les dépendances vers d'autres issues sont sur une ligne seule, la dernière du corps (`Dépend de #n.`), sans autre ligne `Dépend de`.

## Forme
- [ ] Titre `<type>(<zone>): <résumé>` de 70 caractères au plus.
- [ ] Trois labels : le type (`enhancement`, `bug`…), un seul routage (`dev`, `pixelart`, `map` ou `doc`) et `aidp:ready`.
- [ ] Toutes les sections du gabarit de la route sont là, sous leur titre exact, « Aucun. » quand elles sont vides.
- [ ] Langue du projet ; identifiants de code en anglais.
