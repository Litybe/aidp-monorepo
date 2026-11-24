---
type: note
domain: pixel-art
tags: [mistakes, checklist, defects, review]
agents: [pixel-reviewer, pixel-fixer, pixel-artist]
status: active
importance: 0.8
updated: 2026-11-24
source: skill:pixel-art
---

# Erreurs classiques du pixel art (checklist symptôme, correction)

## Tableau des défauts fréquents

Cette checklist liste les erreurs classiques d'un sprite pixel art avec leur symptôme visible et leur correction. Un reviewer la parcourt systématiquement ; la review ne corrige jamais automatiquement : elle demande l'approbation humaine avant tout fix (décision projet M-163/M-168). Après approbation, le fixer corrige tous les défauts majeurs en une seule passe, puis l'asset est re-revu.

| Erreur | Symptôme | Correction |
|---|---|---|
| Pillow shading | anneaux d'ombre autour du contour | lumière directionnelle, penser en volumes |
| Banding | bandes parallèles alignées | varier largeur/décalage, fusionner un ton |
| Jaggies | marches irrégulières | segments réguliers |
| Doubles | ligne 1 px qui grossit dans les coins | retirer le pixel d'angle |
| Orphelins | pixels isolés | fusionner dans un cluster ou retirer |
| Couleurs quasi identiques | écart de couleur (delta E) inférieur à 3 (défaut en review ; le seuil de fusion à la création de palette est 6) | fusionner (`lint similarColors`) |
| Trop de couleurs | plus que le maximum de la taille (grille : 16 px au plus 8 ; 24-32 px 8-16 ; 48-64 px au plus 24) | réduire les ramps |
| Alpha partiel / halo | bord semi-transparent | 0 ou 255 seulement |
| Saturation partout | tout crie, rien ne ressort | désaturer le secondaire |
| Silhouette molle | pose illisible en aplat | ouvrir les formes, exagérer |
| Contour irrégulier | épaisseur variable | 1 px partout |
| Détails sous-pixel | traits d'1 px qui disparaissent en mouvement | simplifier, grossir |

## Défauts propres aux assets générés par IA

Les sorties d'un générateur IA ajoutent des défauts récurrents : bruit de couleurs (dizaines de tons quasi identiques, 36 couleurs sur une potion de 32 px), halo ou faux anti-aliasing, mixels (pixels de tailles différentes, diagonales floues), boil (détails redessinés différemment à chaque frame), dérive d'identité (visage ou couleurs qui changent entre frames), anatomie fondue (mains en bouillie, membre en trop), mauvaise orientation (de face au lieu de profil), échelle incohérente entre assets, canevas d'animation agrandi, animation figée, amplitude excessive, détail inventé (objet tenu absent du brief).

## Corrections types

- **Bruit de couleurs** : `reduce_colors` vers la palette puis `color_remap` des doublons.
- **Mixels** : `unzoom_image` ou `correct_pixelart` (strength 0.1 d'abord), sinon redessiner.
- **Boil** : copier la frame précédente et ne modifier que ce qui bouge (`cel_copy`).
- **Dérive d'identité** : recoller les zones fixes depuis la frame de référence.
- **Anatomie fondue** : inpaint ciblé puis retouche manuelle.
- **Échelle incohérente** : régénérer avec l'ancre de style, jamais rescaler. Si l'ancre ou la frame de départ a elle-même la mauvaise taille, régénérer reproduit l'écart : mesurer la bbox du corps et escalader (entier, nearest) avant de générer (voir PixelHood/notes/pixel-animation/canevas-pixellab-avant-animation.md).
- **Glissement des pieds** : réaligner l'ancre (`anim_offset`, `cel_update`).

## Seuils d'acceptation

Pour qu'un asset soit livrable : 100 % des pixels opaques dans la palette projet, alpha binaire, nombre de couleurs dans la plage (16 px : au plus 8 ; 24-32 px : 8-16 ; 48-64 px : au plus 24 ; tileset complet : au plus 32), score de qualité d'au moins 85, un seul style de contour par set, aucun flag d'animation.

## Priorisation

Une fois la correction approuvée, corriger d'abord ce qui se voit à l'échelle réelle (silhouette, palette, pose), puis la propreté (jaggies, orphelins), enfin les détails. Si moyenne de notation inférieure à 4 ou un critère inférieur ou égal à 2, les corrections sont obligatoires.
