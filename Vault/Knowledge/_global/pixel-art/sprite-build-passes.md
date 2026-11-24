---
type: note
domain: pixel-art
tags: [workflow, sprite, construction, passes]
agents: [pixel-art-director, pixel-artist, pixel-fixer, pixel-reviewer]
status: active
importance: 0.8
updated: 2026-11-24
source: skill:pixel-art
---

# Construction d'un sprite par passes (workflow brief vers export)

## Ordre du workflow pixel art

Le workflow pixel art d'un asset suit toujours le même ordre : setup, brief, palette, construction par passes, animation, revue, export. Sauter une étape (surtout la palette avant le dessin) produit des couleurs "au pif" et des retouches coûteuses. Le sprite doit rester lisible à taille réelle (scale 1-2), cohérent avec la palette et vivant en mouvement.

- **Setup** : lire le profil projet (dossier sprites, palette maîtresse, tailles imposées, noms de tags).
- **Brief** (5-8 lignes) : sujet, format imposé (canevas, nb de frames, durée), vue (side, top-down, 3/4), palette (existante ou à créer), style (contour noir, sélectif, aucun ; niveau de détail), lumière (défaut haut-gauche), usage en jeu (fond d'affichage, échelle écran).
- **Palette avant le dessin** : une palette est un ensemble de ramps nommées (ombre vers lumière), jamais une liste de couleurs.
- **Construction**, **animation**, **revue** (corrections soumises à l'approbation humaine, re-revue après chaque passe de correction), **export** (validation Unity puis export spritesheet).

## Les six passes de construction (build passes)

La construction d'un sprite se fait en six passes, avec un aperçu (`preview`) après chaque passe, sinon on dérive sans le voir.

1. **Silhouette / masse** en une couleur : reconnaissable remplie en noir (test de silhouette), avec des trous négatifs (entre bras et corps, entre les jambes).
2. **Couleurs plates** : couleur de base de chaque matériau, séparées par la valeur (clair/sombre) plutôt que par la teinte.
3. **Ombrage** : 3 tons à 16 px, 3-4 à 32 px, 4-5 à 48-64 px par matériau (minimum 3), une seule source de lumière, volumes cohérents.
4. **Contour** : noir teinté, sélectif ou aucun, identique sur tout le set.
5. **Détails et highlights** : rares, là où l'œil doit aller (1-3 pixels spéculaires).
6. **Nettoyage** : orphelins, jaggies, doubles, anti-aliasing manuel, puis `lint`.

## Règles d'or non négociables

Ces règles s'appliquent à tous les assets d'un jeu pixel art ; un écart doit être justifié dans le brief.

| Règle | Valeur |
|---|---|
| Couleurs par personnage | selon la taille (grille : 16 px au plus 8 ; 24-32 px 8-16 ; 48-64 px au plus 24), hors transparent ; tons par ramp : 3 à 16 px, 3-4 à 32 px, 4-5 à 48-64 px |
| Source de lumière | une seule, identique pour tout le set |
| Alpha | 0 ou 255 uniquement (sauf FX translucide voulu) |
| Redimensionnement | entier uniquement (x2, x3), filtre nearest ; jamais de scaling d'un asset pour l'adapter |
| Contour | épaisseur constante (1 px) dans tout le set |
| Marge | au moins 1 px si un contour extérieur ou un mouvement doit tenir |

Le format imposé (canevas, nombre de frames, durée, palette) est une loi : on adapte le design au format, jamais l'inverse. Le contraste de valeur sujet/fond se vérifie avec un aperçu sur la couleur du décor.

## Tailles usuelles et ancre

Les tailles de canevas courantes : 16x16 (rétro, tuiles, icônes), 24x24 et 32x32 (personnage d'action), 48-64 px (personnage détaillé, multiples pour les boss). Le personnage occupe souvent 70-90 % de la hauteur du canevas, pieds sur la dernière ligne utile (ligne d'ancre).

- Le canevas d'animation est **fixe** pour toutes les frames d'une entité, assez grand pour l'attaque la plus large.
- Les pieds restent sur la même ligne (ancre) sauf pendant un saut.
- Un fichier `.aseprite` par entité, toutes ses animations en tags, nom en minuscules ; les calques préfixés `_` sont ignorés à l'export (références, guides).
- Pour un petit sprite (<= 32 px), un seul calque `body` évite les problèmes d'outline ; on ne découpe que les parties animées indépendamment (arme, cape, FX).

## Itération et arrêt

Après chaque passe, formuler trois défauts concrets avec coordonnées, soumettre les corrections à l'approbation humaine (la review ne corrige jamais automatiquement, décision projet M-163/M-168) ; après approbation, corriger tous les défauts majeurs en une seule passe, puis re-mesurer et re-revoir. Un asset ne part jamais sans revue (lint, audit d'animation, validation Unity). Voir aussi les notes sur les lignes et clusters, l'ombrage, le contour et la revue notée.
