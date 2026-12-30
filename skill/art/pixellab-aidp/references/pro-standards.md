# Standard professionnel — sprites générés par IA puis finis à la main

Barre de qualité commune aux agents `pixel-*` du pipeline aidp `pixelart`. Création : skill `pixellab-pip`, et lui seul. Retouches d'un sprite existant : `aseprite-retouche` (références palette, tileset). Règles de fond et contrôle : `pixel-review` (références fundamentals, animation, cycles, principles).

## 1. Critères d'acceptation (tous obligatoires)

| Axe | Seuil |
|---|---|
| Palette | 100 % des pixels opaques dans la palette du projet (Rosy 42 par défaut). Alpha 0 ou 255 uniquement. |
| Couleurs utilisées | 16 px : ≤ 8 · 24-32 px : 8-16 · 48-64 px : ≤ 24 · tileset complet : ≤ 32. Aucune paire quasi identique. |
| Score `pixelart_workbench score` | ≥ 85 statique, ≥ 85 par animation. |
| Grille | 1 pixel logique = 1 pixel image. Aucun mixel (pixels de tailles différentes), aucun redimensionnement non entier. |
| Lisibilité | Sujet identifiable à 1x sur le fond de jeu ; silhouette lisible remplie en aplat. |
| Lumière | Source unique, haut-gauche par défaut, identique sur tout le set. |
| Contour | Un seul style par set (noir 1 px, sélectif ou aucun), épaisseur constante. |
| Format | Canevas, nombre de frames, durées, tags, pivot conformes au brief et au profil projet. |
| Animation | Boucle invisible, ancre stable (pieds / base), aucun scintillement de détail, identité constante. `anim_fit.py` : aucun flag (`frozen`, `over_amplitude`, `anchor_moves`, `duplicate_frames`, `touches_top`, `loop_jump`). |

## 2. Défauts typiques de l'IA (à chercher systématiquement)

| Défaut IA | Symptôme | Correction |
|---|---|---|
| Bruit de couleurs | dizaines de tons quasi identiques (36 sur une potion 32 px) | `reduce_colors` sur la palette, puis `color_remap` des doublons |
| Halo / faux AA | bord semi-transparent ou ton clair autour du contour | alpha binaire, supprimer le liseré, AA seulement entre couleurs internes |
| Mixels / grille cassée | pixels doubles, diagonales floues | `unzoom_image` / `correct_pixelart` (0.1), sinon redessiner |
| Boil / scintillement | détails redessinés différemment à chaque frame | copier la frame précédente, ne modifier que ce qui bouge |
| Dérive d'identité | visage, couleurs, accessoires qui changent entre frames ou directions | recoller les zones fixes depuis la frame de référence ; ancre de style |
| Anatomie / objets fondus | mains en bouillie, membre en trop, arme qui traverse le corps | inpaint ciblé (`inpaint_image_pro_flash`) puis retouche Aseprite |
| Pillow shading | ombre en anneau, lumière au centre | ré-ombrer par volume, lumière d'un côté |
| Banding | bandes parallèles d'égale largeur | varier largeur/décalage, fusionner un ton |
| Détails sous-pixel | traits d'1 px qui clignotent en mouvement | simplifier, grossir ≥ 2 px |
| Glissement | pieds / base qui bougent dans un idle ou une marche | réaligner l'ancre (`anim_offset`, `cel_update`) |
| Mauvaise orientation | sprite généré de face alors que la vue est de profil | rotation `create_character v3` ou `create_image_pro_flash` + `source_image_id` |
| Échelle incohérente | densité de détail différente entre assets du set | régénérer avec l'ancre de style, jamais rescaler |
| Canevas agrandi | frames d'animation en 40-48 px pour un sprite 32 px | `anim_fit.py fit` : une seule boîte de recadrage pour toutes les frames |
| Animation figée | < 1 % des pixels changent entre frames (flag `frozen`), vu en skeleton-v3 `idle` à 32 px | refaire en `animate_character(mode="v3")` |
| Amplitude excessive | haut du sprite qui bouge de plus que le brief (flag `over_amplitude`), sprite qui touche le bord (`touches_top`) | un nouvel essai, sinon `anim_offset` / recopie des zones fixes dans Aseprite |
| Détail inventé | bras, objet tenu ou effet absent du brief (buée, particule), surtout avec une image de référence | inpaint ciblé ou effacement dans Aseprite, frame par frame |

## 3. Prompt Pixellab de niveau pro

Anglais, une entité, 1-3 phrases : `<sujet + matière> , <couleurs dominantes>, <forme/silhouette>, <pose ou état>, clean pixel art, <style contour>, <niveau d'ombrage>, <éclairage> light`.
- Bon : "rusty iron longsword with a leather-wrapped grip and a small ruby pommel, diagonal blade, clean pixel art, 1px dark outline, 3-tone shading, top-left light".
- Éviter : décor, texte, "realistic", "4k", termes de rendu 3D, plusieurs sujets, adjectifs vagues ("cool", "epic").
- Jamais de négation ("no 3/4 view", "no gradient") : ignorée ou effet inverse. Dire ce qu'on veut : "in side profile facing right".
- Jamais de chiffre de format dans le texte (taille, nombre de couleurs, nombre de frames) : ce sont des paramètres ou du post-traitement (`references/constraints.md`).
- Animation : décrire le mouvement seul — d'abord ce qui reste immobile ("stands perfectly still with feet planted"), puis la zone qui bouge, puis le mouvement secondaire ("cape sways gently with a delay"). L'amplitude écrite ("by one pixel") est une indication, pas une garantie : elle se mesure après.
- Toujours : `seed` noté, `view` du jeu, palette + `palette_name` + `max_colors`, ancre de style dès le 2e asset.

## 4. Ordre de travail pro

brief (format, palette/ramps, lumière, plan d'animation) → génération Pixellab (meilleur outil) → verrouillage palette → import Aseprite → revue chiffrée → corrections main (≤ 3 défauts majeurs à la fois) → re-revue → export Unity. Un asset ne part jamais sans revue.
