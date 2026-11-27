# Workflow personnage validé par l'utilisateur (2026-11-18, « presque parfait »)

Fait à la main sur le site Pixellab pour Garance (échelle, PixelHood #498). C'est LA recette par défaut pour un sprite et une animation de personnage. Elle prime sur les autres tableaux du skill.

## 1. Le personnage (v3 depuis la ref, une fois)

Changement de l'utilisateur (2026-11-19) : la création passe en **mode v3**, plus en Pro. `create_character(mode="v3")` avec la ref du perso en `reference_image_url`. v3 garde la ref telle quelle comme vue **south** et dessine les autres directions : la ref doit être **de face, face caméra** (sinon tout le jeu de directions est décalé). En v3, pas de `concept_image_url`, `style_image_url`, `style_character_id`, `palette` ni `max_colors` (Pro seulement) : la palette se verrouille à l'animation (`palette` de `animate_character`) et, si une rotation sert telle quelle, par `reduce_colors` Rosy 42.

Paramètres selon l'asset : `body_type` = `humanoid` ou `quadruped` (alors `template` = bear|cat|dog|horse|lion, obligatoire ; v3 ne fait un quadrupède qu'avec une ref) ; autre créature ou objet = `create_object_pro_flash` / `create_1_direction_object` puis `animate_object` v3. `view` = `side` (Sidescroller), `low top-down` ou `high top-down`. `size` : omis = taille de la ref (conseillé ; un `size` rend la sortie carrée). `n_directions=4` (south/east/north/west) suffit pour un platformer. Perso déjà créé (`character:<id>`) : le réutiliser, pas de création.

MCP :
```
create_character(mode="v3", body_type=<humanoid|quadruped>, template=<si quadruped>, view=<side|low top-down|high top-down>,
  n_directions=4,
  description=<le perso, court>,
  reference_image_url="upload:<ref>")                # ref du perso, de face (south), fond transparent
```
Coût : ceil(w*h*8/65536) de la ref, minimum 1 (ref Garance 23x32 = 1 génération ; 128x128 = 2). Ref Garance : `C:\Users\Litybe\Pictures\ref.png` (23x32, de face, fond gris opaque → `remove_background` d'abord).
Variante d'un perso déjà créé : `create_character_state(character_id, edit_description=<pose>, palette=<Rosy 42>)` (10 gén.).

## 2. L'animation (v3 standard, jamais skeleton-v3)

Site : Custom animation v3, Direction = celle de l'animation (**North** (dos) pour l'échelle ; south, east, west selon le besoin, une animation par direction), Model v3, frame count 6, keep the first frame **true**, Start frame = la frame de cette direction du personnage/état créé en 1, palette Rosy 42.

MCP :
```
animate_character(character_id=<id de l'étape 1>, mode="v3", directions=[<north|south|east|west>],
  custom_start_frame_url=<URL https de la rotation de CETTE direction, lue avec get_character>,  # le schéma character: est refusé
  frame_count=6,                                     # pair, 4-16 keep_first_frame=true,
  palette=<Rosy 42>, palette_name="Rosy 42",
  action_description=<voir modèle>)
```
Coût : ~1 génération par direction à 32-64 px.

## Modèle de description d'animation (validé)

Une description cinématique : le geste en détail, la direction du regard/caméra, le centrage, caméra fixe, style. Modèle mot pour mot pour la montée d'échelle :

> The character grasps the ladder rungs with both hands, pulling the body upward with rhythmic, alternating arm movements. Each step involves a firm grip and a controlled heave, lifting the legs to find the next rung with steady, repetitive momentum. The character faces away from the camera, climbing away from the camera with heels kicking up towards the viewer. The motion remains centered as the character climbs vertically up the screen. Static camera, completely locked-off shot. Maintain the crisp 2D pixel art aesthetic, thick outlines, flat colors, and the strict original perspective throughout the entire fluid animation.

Pour une autre action : même structure (geste principal + rythme ; orientation par rapport à la caméra ; mouvement centré ; « Static camera, completely locked-off shot. » ; la dernière phrase de style telle quelle).
