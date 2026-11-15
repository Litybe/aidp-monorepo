# Gabarit du corps d'issue — route `pixelart`

Lu par le flow `game-art` : `art-produce` (critères `CA-n`, tailles, frames, durées, fichiers, notes de
BIBLE), `art-review` (chaque critère mesuré sur une copie, palette, canon) et `art-import` (réglages
Unity). Les sections suivent cet ordre. Une section sans contenu reste avec la mention « Aucun. ».
Supprime seulement les commentaires `<!-- -->`.

Règles :
- **Pixellab fait le rendu final.** Aseprite dessine une référence et fait des retouches mineures.
  N'écris ni méthode, ni grille de pixels, ni liste de couleurs, ni dessin à la main : le pipeline les
  ignore et un critère de ce type compte au plus comme mineur.
- **Budget.** Le plafond est de 10 générations Pixellab par issue, toutes étapes comprises. Si même le
  plan minimal le dépasse, le flow s'arrête en `blocked` : limite le nombre d'assets, d'états et de
  variantes.
- **Un asset principal** par issue, nommé en premier dans le titre.
- **Réglages Unity.** Pas de `.meta` dans la PR de production : `art-import` les crée et applique les
  valeurs de l'issue. Ne cite PPU, filtre, pivot ou `spriteBorder` que s'ils s'écartent du profil du
  projet. La revue reporte ces critères au test Unity.

~~~markdown
## Contexte
<!-- 2 à 4 phrases : pourquoi cet asset, où il apparaît en jeu. Notes de canon (`.claude/BIBLE/…`),
issues liées (`Voir #8`). Une dépendance va sur la dernière ligne du corps : `Dépend de #12.` -->

## Objectif
<!-- Une phrase : l'asset livré et ce qu'il permet de voir en jeu. -->

## Format
| Paramètre | Valeur |
|---|---|
| Type d'asset | `item_animation` |
| Vue | `side` |
| Canevas | 32 × 32 px |
| Palette | `rosy-42` |
| Asset de départ | Aucun. |
| Référence de style | `Assets/<dossier>/lantern_old.png` |

<!-- Type d'asset : `item`, `item_animation`, `character`, `character_animation`, `ui`, `ui_animation`,
`tileset`, `tileset_animation`, `map_assets`, `image`. Vue : `side`, `low top-down`, `high top-down`. -->

## Direction artistique
<!-- Sujet, matière, silhouette, point focal, ambiance, décor sur lequel il doit rester lisible.
Assets existants à égaler, avec leur chemin. -->

## Animation
<!-- Asset statique : « Aucun. », et une ligne par variante dans « Livrables ». -->
| Tag | Frames | Durée par frame | Boucle | Mouvement |
|---|---|---|---|---|
| `idle` | 4 | 150 ms | oui | la flamme oscille, le corps reste fixe |

## Livrables
<!-- Dossier donné par `mcp__aseprite__project_profile`. -->
| Fichier | Statut | Contenu |
|---|---|---|
| `Assets/<dossier>/lantern.aseprite` | nouveau | source, tags ci-dessus |
| `Assets/<dossier>/lantern.png` et `lantern.json` | nouveau | sheet exportée pour Unity |

## Critères d'acceptation
<!-- Mesurables : canevas, frames, ms, tags, palette, fichiers. -->
- [ ] **CA-1** — Étant donné `lantern.aseprite`, quand on l'inspecte, alors le canevas fait 32×32 et le tag `idle` a 4 frames de 150 ms.
- [ ] **CA-2** — Étant donné toutes les frames, quand on applique le lint avec la palette, alors aucun pixel n'est hors palette.
- [ ] **CA-3** — Étant donné le sprite exporté, quand on valide pour Unity, alors `unity_validate` ne rend aucune erreur.

## Scénarios de test
| ID | Type | Outil | Données / étapes | Résultat attendu | Couvre |
|---|---|---|---|---|---|
| T-1 | Mesure | `sprite_inspect`, `tag_list` | `lantern.aseprite` | 32×32, `idle` : 4 frames, 150 ms | CA-1 |
| T-2 | Mesure | `lint` | palette `rosy-42` | 0 pixel hors palette | CA-2 |
| T-3 | Mesure | `anim_audit` | tag `idle` | boucle sans saut d'ancre | CA-1 |
| T-4 | Mesure | `unity_validate` | profil du projet | 0 erreur | CA-3 |

## Hors périmètre
- Code C#, Animator câblé, prefab, placement en scène (issue `dev` à part).
- Placement dans LDtk (route `map`).

## Actions dans l'éditeur
<!-- Câblage restant ; « Aucun. » sinon. -->

## Définition de terminé
- [ ] Tous les CA cochés, chaque T passe.
- [ ] Aucun fichier hors de la table « Livrables », sauf les `.meta` générés et les aperçus.
~~~
