---
type: note
domain: unity
tags: [pixel-perfect, camera, ppu, urp, 2d]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-playtester]
status: active
importance: 0.75
updated: 2026-11-11
source: knowledge:unity-2d-urp
---

# Pixel perfect camera : PPU, résolution de référence et rendu net

## Principe

Un jeu pixel art 2D doit afficher chaque pixel de sprite comme un carré net d'un nombre entier de pixels écran, sans flou ni scintillement. Sous URP 2D, le composant **Pixel Perfect Camera** (package 2D Pixel Perfect, ou composant intégré URP 2D selon la version) pilote la taille orthographique de la caméra pour y parvenir.

## Réglages clés

| Réglage | Rôle | Valeur typique |
|---|---|---|
| Assets Pixels Per Unit (PPU) | nombre de pixels de sprite par unité Unity ; identique pour tous les sprites et tilemaps | 16 ou 32 ; un seul PPU dans tout le projet |
| Reference Resolution | résolution de design du jeu | 480x270 ou 320x180 (16:9) |
| Upscale Render Texture | rend dans une texture de la résolution de référence puis agrandit ; évite le jitter du sous-pixel | activé pour un rendu très net |
| Pixel Snapping | aligne les sprites sur la grille de pixels | activé si Upscale Render Texture est désactivé |
| Crop Frame | ajoute des bandes noires pour garder le ratio | selon le design |
| Stretch Fill | remplit l'écran quand Crop Frame est actif | optionnel |
| Filter Mode (texture) | Point (no filter) | toujours |
| Compression (texture) | None | toujours |

## Pourquoi PPU et résolution de référence

Le nombre d'unités visibles = résolution de référence divisée par PPU. Exemple : 480x270 à PPU 16 donne 30x16,9 unités ; à PPU 20 donne 24x13,5 unités. Une caméra orthographique de taille 8,4 voit 16,9 unités en hauteur à PPU 16. La résolution de référence doit diviser proprement la résolution écran pour que le facteur d'échelle soit entier (par exemple 1920x1080 = 4x 480x270).

## Pièges

- Plusieurs PPU différents entre sprites et tilemaps : des pixels de tailles différentes (mixels).
- Filtre bilinéaire ou compression sur les textures : flou et artefacts de couleur ; régler Point (no filter) et Compression None.
- Position non entière des sprites en mouvement : vibration (jitter) ; activer le snapping ou l'Upscale Render Texture, et suivre le joueur avec une caméra dont la position est arrondie au pixel (1/PPU).
- Suivi de caméra fluide par lissage : arrondir la position finale à la grille de pixels.
- Rotation d'un sprite pixel art : détruit la grille de pixels ; préférer des frames dessinées.
- Les effets de post-process (bloom, vignette) agissent sur l'image finale : tester en rendu pixel perfect.
- Les Global Light 2D n'éclairent que le sorting layer qui les cible : un tilemap sur un layer non éclairé apparaît noir.

## Parallaxe

Chaque couche de parallaxe se déplace d'un multiple du pixel (arrondi sur la grille) pour éviter les micro-vibrations ; une couche lointaine peut se déplacer d'un pixel tous les 2 pixels de caméra.

## Vérification

Contrôler à la résolution cible et en fenêtre redimensionnée : chaque pixel de sprite doit avoir la même taille à l'écran. Utiliser la Game view avec la résolution de référence, et un test visuel de scroll lent pour détecter le shimmering.
