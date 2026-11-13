---
type: note
domain: pixel-art
tags: [shading, light, pillow-shading, materials]
agents: [pixel-art-director, pixel-artist, pixel-fixer, pixel-reviewer]
status: active
importance: 0.75
updated: 2026-11-11
source: skill:pixel-art
---

# Ombrage et lumière en pixel art (shading)

## Une source de lumière par set

L'ombrage pixel art commence par le choix d'une seule source de lumière, fixée dans le brief et identique pour tous les assets d'un set. Défaut : haut-gauche, légèrement devant. Les faces orientées vers la lumière sont claires, les autres sombres, selon le volume et non selon le contour. L'ombre portée tombe à l'opposé de la lumière. En side-view, la surface du dessus d'un décor est la plus claire.

## Tons par matériau

| Taille du sprite | Tons par matériau |
|---|---|
| 16 px | 3 (ombre, base, lumière) |
| 32 px | 3-4 |
| 48-64 px | 4-5 |

La ramp complète va de ombre profonde, ombre, base, lumière à highlight (rare). Répartition indicative dans un sprite : la base est la couleur la plus présente, la lumière couvre 20-30 % de la surface, l'ombre 30-40 %, le highlight moins de 5 %.

## Pillow shading (erreur n°1)

Le **pillow shading** est une ombre en anneaux concentriques qui suivent le contour avec la lumière au centre ; il aplatit le volume. Correction : penser en volume (sphère, cylindre, boîte), pousser la lumière d'un côté et l'ombre de l'autre, garder le bord éclairé clair.

## Ombre de contact, rim light et matériaux

- **Ombre de contact / occlusion** : là où deux volumes se touchent (bras sur torse, cou sous la tête), utiliser le ton le plus sombre de la ramp.
- **Rim light / reflet de rebond** : un ton plus clair sur le bord côté ombre donne du volume et sépare du fond ; à utiliser avec parcimonie.
- **Métal** : fort contraste, highlights durs, reflets du ciel et du sol.
- **Tissu** : transitions douces, plis en Y ou Z.
- **Peau** : ramp chaude, ombre qui tire vers le rouge ou le violet.
- **Cheveux** : mèches en clusters, highlight haut-gauche.

## Banding et dithering dans l'ombrage

Éviter 2 bandes parallèles d'égale largeur côte à côte (banding). Pour une transition de ton, on peut ditherer (voir la note anti-aliasing et dithering) ou fusionner un ton. Les ombres saturées et sombres sont riches ; les gris sont légèrement teintés, jamais neutres purs (voir hue shifting).

## Lumière et hiérarchie dans un jeu

La hiérarchie visuelle est joueur > ennemis > objets interactifs > décor : saturation et contraste décroissent dans cet ordre. Les plans lointains sont désaturés (environ saturation -20, contraste -15, luminosité +15) pour que le plan de jeu reste la zone de plus fort contraste. La lumière ne change jamais de côté entre les frames d'une animation (solid drawing).

## Vérification

À l'aperçu, contrôler : lumière cohérente, ombre de contact présente, aucun anneau autour du contour, valeurs distinctes en niveaux de gris (test : desaturer une copie avec `color_adjust saturation:-100`). Au revue, le critère "Lumière / volume" vaut 5 quand la source est unique et que les volumes se lisent ronds ou plats comme voulu.
