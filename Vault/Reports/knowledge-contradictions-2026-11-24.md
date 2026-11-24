# Audit des contradictions — Vault/Knowledge — 2026-11-24

Périmètre : 279 notes actives (`_global`, PixelHood, aidp, aidp-monorepo, aidp-studio, `_inbox`). Exclus : `_journal/` (logs). `_archive/` consulté uniquement pour vérifier les remplacements.
Méthode : 5 audits thématiques en parallèle (pixel-art/animation, PixelLab/art, design/level/LDtk, Unity/C#, outillage AIDP), puis vérification des citations clés à la main. Chemins relatifs à `Vault/Knowledge/`.

## 0. Causes racines

1. **Migration aidp → aidp-monorepo mal finalisée.** Les mémoires M-76 à M-165 ont été archivées dans `aidp/_memories/_archive/` le 2026-11-19 17:21. Elles ont été recopiées à l'identique, au statut actif, dans `aidp-monorepo/_memories/` à 18:21:58, sans `superseded_by`. Cette copie a **réactivé des recettes PixelLab déjà remplacées** : Pro, profil, descriptions courtes. Deux cas aggravent le problème :
   - **M-147** existe deux fois, avec des contenus opposés. Dans `aidp/_archive`, c'est « prompt cinématique » ; dans `aidp-monorepo`, c'est « courte et simple ».
   - **M-166** est active dans `aidp`, mais archivée dans `aidp-monorepo`.
   - Les chaînes de remplacement sont cassées. M-158 (archivée) « remplace M-144, 145, 147, 153, 157 », qui sont pourtant actives. M-152 porte `supersedes: M-147`.
2. **Les notes `_global` du 2026-11-11 n'ont pas été mises à jour après les décisions utilisateur des 18-22/11** : v3, pas de template ni de skeleton, `keep_first_frame`, fix soumis à approbation humaine.
3. **Les autorisations ponctuelles de session ont été enregistrées comme préférences permanentes** : M-114, M-120, M-89.
4. **Les index générés se contredisent eux-mêmes**, dans `_aidp.md`, `_aidp-monorepo.md`, `__global.md`, `_PixelHood.md`, `__inbox.md` et `_aidp-studio.md` :
   - « Éditable à la main / rien ne l'écrase » (l. 16-17) contre « toute édition manuelle sera écrasée » (pied de page) ;
   - section `_memories` « _(vide)_ » alors que les dossiers sont remplis ;
   - `_global/_global.md:16` annonce « unity (9 notes) » alors qu'il y en a 10.

---

## 1. Gravité haute

### Outillage / process AIDP
| # | Contradiction | A | B | Verdict |
|---|---|---|---|---|
| H1 | **Modèle des sous-agents** | « Sonnet low uniquement » : `_global/_memories/general/lesson/M-37…:16`, `PixelHood/_memories/tooling/preference/M-60…:21`, `M-68…:21` | « Haiku pour lire/git, Sonnet pour écrire » : `aidp/…/M-71…:20`, `M-73…:21`, `aidp-monorepo/…/M-76…:21`, `M-80…:21`, M-122/134/139 | La règle Haiku+Sonnet est plus récente (12-13/11). Archiver M-37, M-60 et M-68, ou les nuancer. Dans le repo, `skill/templates/dev-aidp.yaml:240` lance `refix` en **haiku**, ce qui contredit M-71/M-73 et `_global/…/M-33:16`. |
| H2 | **PR et merge** | `aidp-monorepo/…/M-93…:22` : « demander avant de créer la PR et de la merger » | `M-114…:21` et `M-120…:22` : créer la PR et merger quand c'est vert | M-114 et M-120 sont des autorisations de session. Les marquer ponctuelles ou les archiver. |
| H3 | **Après un merge** | `M-103…:20` et `M-96…:21` : reconstruire, réinstaller et relancer le daemon | `M-194…:22` (ne pas rebuild sans demande), `M-195…:23`, `M-121…:22` (demander avant de redémarrer) | M-194 et M-195 sont les plus récentes (22/11). Archiver M-103 et M-96. |
| H4 | **Terminal intégré** | `aidp-monorepo/…/M-78…:22` : ConPTY + alacritty + rendu egui | `M-160…:21` : « ne veut pas de PTY… Ne pas proposer de PTY » | M-160 est plus récente, mais le code suit M-78 (`src/aidp-desk/src/pages/terminal/pty.rs:1`). **À trancher.** |
| H5 | **Disques C: et D:** | `_global/…/M-36…:16` (« Install nothing on C: »), PixelHood M-59 et M-67 ; projet sur `D:\CLAUDE_UNITY\…` (M-34:16, PixelHood M-2:19) | `M-128…:22`, `M-140`, `M-111`, `M-133` : projets Unity dans `C:\UNITY_PROJECT\PixelHood…` | Fixer le chemin canonique et une éventuelle exception pour C:. |

### PixelLab / art
| # | Contradiction | A | B | Verdict |
|---|---|---|---|---|
| H6 | **Création d'un personnage : Pro ou v3** | Pro : `aidp-monorepo/_memories/art/convention/M-146…:21`, `M-151…:21`, `incident/M-148…:22` | v3 : `M-169…:22`, `M-172…:21`, `aidp/…/M-166…:20`, `_global/tooling/pixellab-characters-and-animation.md:14` | **v3** (décision du 19/11). M-146, M-148 et M-151 sont des résidus de migration. |
| H7 | **Description d'animation** | Courte : `aidp-monorepo/…/M-147…:21`, `M-173…:21`, M-149, M-154, M-157, M-170 | Cinématique longue : `aidp/…/M-166…:20`, `_global/tooling/pixellab-prompts-and-hard-constraints.md:31`, `pixellab-characters…:14` | La chronologie se contredit entre les deux dossiers. **À trancher.** |
| H8 | **Les notes `_global` PixelLab se contredisent entre elles** | `pixellab-characters…:14` : `create_character(mode="v3")` | `pixellab-prompts…:49`, `pixellab-tool-selection-and-cost-policy.md:33`, `pixellab-characters…:24` : `create_character_pro_flash` ; `prompts:37,40` déconseille v3 | La l. 14 « prime sur tout le reste ». Mettre à jour les autres notes. |
| H9 | **Templates et skeleton** | `pixellab-characters…:14` : « Jamais skeleton-v3, ni template, ni pixminimax » | Même note, l. 40, 42, 43, 46 et 56 ; `_global/pixel-animation/dash-hurt-death-timings.md:36` (« animations générées par template ») | La l. 14 fait foi. Purger les tableaux. |

### Level design / LDtk (PixelHood)
| # | Contradiction | A | B | Verdict |
|---|---|---|---|---|
| H10 | **Le verrou double saut ne verrouille rien** | `PixelHood/notes/level-design/room-design-rules-pixelhood.md:22-23` : gap sans capacité ≤ 9 **et** gap double saut « cible 9 » ; `mechanics/player-movement-constants.md:34` | La physique de la même note : saut simple 11,4 cellules (13,2 avec coyote). `_global/level-design/ability-gates-and-backtracking.md:29,36` : le double saut se verrouille en hauteur, avec une marge ≥ 1,5 au-dessus du maximum | La valeur 13,3 est une **hauteur** (2 × H), pas une portée. Les notes PixelHood sont fausses. |
| H11 | **Le verrou dash ne verrouille rien** | `player-movement-constants.md:35`, `ability-gating-and-progression.md:21`, `room-design-rules…:24` : gap dash ≤ 8 | 8 < 11,4 (saut simple). `_global/…/ability-gates…:30` : « jamais un simple trou » | `_global` fait foi. |
| H12 | **Champ `px` d'une entité LDtk** | `_global/tooling/ldtk-format-and-autolayers.md:40` : « coin haut-gauche… ancrage = px + pivot × taille » | `PixelHood/notes/tooling/ldtk-entite-px-centre-pivot.md:14` (et `_inbox`) : `px` = pivot/centre, coin = px − W/2 | La note PixelHood est juste (incident PR 469). **La note `_global` est fausse.** |
| H13 | **Clés d'`ItemType`** | `PixelHood/notes/mechanics/lock-entities-and-placed-items.md:34,40` : `Armor` | `PixelHood/_memories/general/lesson/M-22…:17` : « Dent, Coeur_de_galette, Bobinette (pas Tooth/Armor) » | M-22 est observée en run. Une clé `Armor` donnerait un objet désactivé. |
| H14 | **Hauteur de mur franchissable** | `room-design-rules…:25`, `player-movement-constants.md:33` : 6 cellules (90 % de H), « au-delà c'est un verrou » | `_global/level-design/platforming-metrics-and-gap-design.md:27` : 70-80 % de H ; verrou ≥ H + 1,5 = 8,2 | Un mur de 7 serait un « verrou » franchissable au saut. |
| H15 | **PPU de PixelHood** | `PixelHood/notes/level-design/ldtk-layers-and-room-geometry.md:16` : map en PPU 16, caméra « 480 × 270 à PPU 20 », 48 × 27 cellules | `_global/unity/pixel-perfect-camera.md:22,37` : « un seul PPU dans tout le projet » | Avec un PPU unique de 16, on obtient **60 × 33,75 cellules**. La valeur 48 × 27 est reprise dans `room-design-rules…:16`. |

---

## 2. Gravité moyenne

**Outillage AIDP**
- **Emplacement des agents Claude.** `aidp/…/M-53…:24` dit « claude/agent », `aidp-monorepo/…/M-100…:21` dit `~/.claude/agents` hors du repo, et `M-36:20` dit `.claude/` dans le projet. En réalité, ils sont dans `skill/agents/` (depuis le commit 57c21a1).
- **bootstrap.ps1.** `aidp/…/M-54…:24` dit « éviter de relancer », contre M-52:23, M-49:22 et M-96. `src/aidp/bootstrap.ps1:8` lit désormais `CARGO_TARGET_DIR`, donc **M-54 est obsolète**.
- **Batchmode.** `M-111…:22` dit qu'il est impossible quand l'Editor est ouvert (cas de la lane test). `M-124…:23` (et M-110, M-127, M-132, M-136) en fait le mode par défaut. Aucune note ne dit lequel s'applique à la lane test.

**PixelLab / art**
- **`keep_first_frame`** vaut true dans `pixellab-characters…:14`, M-166 et M-150:22, mais false dans `pixellab-characters…:41`, `pixellab-prompts…:42,50` et `pixellab-items-ui-and-icons.md:30`. La note se contredit elle-même.
- **Orientation de la référence.** `M-144…:22` dit « vue de profil », alors que `pixellab-characters…:25` dit « doit être FACE caméra ». M-169 et M-166 disent aussi face.
- **« Uniquement V3 pour toute génération ».** C'est ce que disent M-145:21 et M-153:21, alors que `pixellab-tilesets-maps-and-tile-animation.md:16` impose `mode="pro"`, `pixellab-tool-selection…:39` `create_image_pro` et `pixellab-items…:16` `pro_flash`. Il faudrait limiter M-145 et M-153 aux personnages.
- **Source de l'image de référence.**
  - `_global/…/M-33:18` (stage `generate_reference` Aseprite) et `PixelHood/…/M-32:16` (Aseprite) se contredisent avec `PixelHood/…/M-193:23` (stage retiré) et `aidp-monorepo/…/M-197:23` (référence Pixellab).
  - M-193 et M-197 font foi.
- **Correction automatique ou approbation humaine.** `_global/pixel-art/review-scoring-and-lint.md:40,50` (boucle de 3 fix) et `pixellab-delivery-to-unity-and-acceptance.md:16` décrivent une boucle automatique. M-156, M-163:22 et M-168:21 (19/11) disent : « la review ne corrige plus automatiquement ».
- **Nombre maximal de couleurs par personnage.**
  - Plafond de 16 : `common-mistakes-checklist.md:26`, `sprite-build-passes.md:40`, `review-scoring…:21,35`, `readability-and-silhouette.md:44` et `hue-shifted-ramps.md:31`.
  - Plafond de 24 pour un sprite de 48-64 px : `common-mistakes-checklist.md:49` (la même note que la l. 26) et `pixellab-delivery…:23`.

**Pixel-art / animation (`_global`)**
- **Palette d'un ennemi.** `game-design/enemy-design-roles-and-readability.md:34,58` dit 3-4 couleurs, alors que `common-mistakes-checklist.md:49` en exige 8-16 pour 24-32 px.
- **Nombre de tons.** `shading-and-light.md:23` (3-4 à 32 px) et `hue-shifted-ramps.md:35` (4-5) divergent. Dans `sprite-build-passes.md`, la l. 29 (2-4) contredit la l. 40 (3-5).
- **Torche animée.** `idle-breathing-timings.md:43` et `fx-animation-recipes.md:22` donnent 4-8 frames de 60-80 ms, contre 3-6 frames de 120-200 ms dans `pixel-art/tileset-variation-and-parallax.md:44`.
- **Marche.** Dans `walk-cycle-timings.md`, la l. 43 dit « Contact et Pass ne s'enlèvent jamais », mais la réduction à 2 frames de la l. 41 enlève Pass. Même tableau dans `loops-anchor-and-frame-reduction.md:46`.
- **Squash.** `jump-fall-land-timings.md:32` pose « +1 en largeur = −1 en hauteur », mais les lignes 20 et 24 de la même note donnent −2/−3 contre +1/+2.
- **Smears.** `melee-attack-timings-and-smears.md:16,20` met 3 smears même pour l'épée, alors que `twelve-principles-in-pixels.md:41` dit « un smear suffit le plus souvent ».
- **Anticipation d'une attaque lourde de boss.** `game-design/boss-design-structure.md:53` dit 0,5-1 s, puis « table marteau : 250 ms » dans la même ligne. La valeur de 0,5-1 s est confirmée par `melee-combat-feel-hitstop-iframes.md:32`.
- **Nombre de défauts corrigés à la fois.** `common-mistakes-checklist.md:16` et `pixellab-delivery…:16` disent 3 à la fois, contre un à la fois dans `review-scoring…:49`, `sprite-build-passes.md:60` et `aseprite-mcp…:54`.
- **Échelle incohérente.** `common-mistakes-checklist.md:44` dit « régénérer avec l'ancre », alors que `PixelHood/notes/pixel-animation/canevas-pixellab-avant-animation.md:17,20` constate que régénérer reproduit la même taille et qu'il faut escalader (GH-539).

**Unity / C#**
- **Singleton.**
  - `_global/unity/lifecycle-and-update-loops.md:30` (`[DefaultExecutionOrder(-10000)]` pour un singleton) entre en conflit avec `_global/csharp/unity-csharp-review-checklist.md:38,60` (singleton statique classé Majeur) et `vcontainer-lifetime-scopes.md:55`.
  - Côté PixelHood, `notes/game-design/code-architecture-conventions.md:20` suit la version permissive.
- **Arborescence de PixelHood.** `code-architecture-conventions.md:28,36` (par domaine, `Interface/`, `Assets/Scripts`) contredit `_global/unity/architecture-folders-and-dependencies.md:16,31,41` et la checklist l. 20. Aucune des deux notes ne renvoie à l'exception locale.
- **Shader Graph.** `PixelHood/_memories/code/decision/M-85…:21` l'interdit (fxManager), alors que `_global/unity/shader-urp-structure-srp-batcher.md:16,41-43` le recommande.
- **Playtest.** `PixelHood/notes/tooling/playtest-asserts-evaluated-after-last-step.md:17` dit « part du même état », alors que `playtest-runner-single-scene-unloads.md:14` dit que l'état persistant est hérité.
- **Gravité d'un `?.` sur un objet Unity.** `_global/unity/null-checks-unity-objects.md:45` le classe majeur, `unity-csharp-review-checklist.md:60` bloquant.

**Level / game design (`_global` et PixelHood)**
- **Portée de saut.** `player-movement-constants.md:24` donne 11,4 sans réserve, alors que la décision D4 (canon 23) est encore ouverte (`PixelHood/_memories/general/fact/M-28…:16`). Par ailleurs, M-30 ne cite que D1-D3.
- **Passages.** PixelHood juge confortable un passage de 3 × 2 (`player-movement-constants.md:16`, `room-design-rules…:27`). `_global/…/platforming-metrics…:27` classe ce gabarit « serré » et met le confortable à 4 × 3.
- **Gap obligatoire.** 9 cellules font 79 % de la portée, donc « serré (défi) » selon `platforming-metrics…:22-23`. Cette table se contredit aussi elle-même : 50-65 % contre « ≤ 53 % », avec un trou entre 65 et 75 %.
- **Wall jump.** `player-movement-constants.md:37` exige une paroi « lisse », tout en disant que `ParoiLisse` bloque le grab. La phrase se contredit.
- **Auto-layers.** `ldtk-layers-and-room-geometry.md:39` dit « fermeture de LDtk puis Ctrl+S », alors que `_global/tooling/ldtk-cli-workflow.md:52` donne l'ordre ouvrir, Ctrl+S, fermer.
- **Suppression de salle.** `ldtk-deplacer-salle-sans-commande-move.md:14` fait un `remove-room` direct, alors que `ldtk-cli-workflow.md:35` impose le protocole `ldtk-delete`. `remove-room` et `rename-room` ne figurent pas non plus dans la table des commandes.
- **Première capacité.** `ability-set-and-progression-rhythm.md:20` et `ability-gates…:44` disent 15-30 min, contre ≤ 5 min dans `save-points-pacing-and-onboarding.md:29`.
- **Cadence des capacités.** `ability-set…:20` dit 1-2 h, contre 30-60 min dans `save-points…:37` et 45-60 min dans `save-points…:33`.
- **Taille des salles.** Selon `room-anatomy-silhouette-and-variation.md:22`, une salle fait au moins 2 modules. Pourtant, la l. 31 de la même note et `room-archetypes-and-recipes.md` placent 40-50 % des salles en 1 module.

## 3. Gravité basse (résumé)
- Contour : « 1px » et « thick outlines » dans la même note (`pixellab-prompts…:22,27` contre `:31`). Dans `outline-styles.md:20`, le tableau propose du noir pur, contre « sombre teinté » à la l. 24.
- Directions : « east seule » (`pixellab-characters…:18`), alors que l'échelle utilise « back facing ». Coût de pro_flash : 6-8 (`characters:24`) contre 6-17 (`tool-selection:33`).
- Renard : 48×24 accepté (`PixelHood/…/M-159:22`), contre une référence de 32×24 traitée comme bloquante (`canevas-pixellab…:14`).
- VContainer : un repository en Singleton dans le `GameLifetimeScope` de scène (`feature-walkthrough-layers.md:26` contre `vcontainer-lifetime-scopes.md:18,47`). `is not null` est autorisé sans réserve (`csharp-language-version-and-naming.md:18` contre `null-checks…:24`).
- Seuil de delta E : 6 contre 3 dans la même note (`hue-shifted-ramps.md:36` contre `:50`). Flash FX : 1-2 frames contre 2-3 (`fx-animation-recipes.md:27`). Apex : 80-120 ms contre « ≥ 100-150 ms » (`jump-fall-land-timings.md:22` contre `:48`). Gabarit 48×48 : 4-5 têtes, ce qui est arithmétiquement faux (`character-proportions-templates.md:23`).
- Ennemis : 0 contre 0-2 en salle de plateforme, et 0 contre 0-1 en salle de capacité. Paliers de puits de 14-17, non franchissables au double saut. Tailles de salle : biome contre archétypes. Course de retour au boss : 30-45 s contre 60 s.
- Gateway : `aidp/…/M-44:23` cite `start-gateway-lan.ps1`, qui n'existe plus (remplacé par le launcher et `ui-token.txt`, cf. M-143). `PixelHood/…/M-89:22` (agent autorisé à piloter Unity) n'est pas restreint, alors que M-105:25 dit le contraire.
- aidp-studio M-41 présente comme actif le gotcha `paused`, qui est corrigé selon aidp M-45.

## 4. Doublons à fusionner
- **aidp-monorepo** :
  - « qualité avant vitesse » ×7 (M-107, 108, 115, 125, 130, 131, 138 ; plus M-98, M-102) ;
  - batchmode ×6 (M-110, 117, 124, 127, 132, 136) ;
  - plan en Opus ×5 (M-106, 109, 118, 123, 137) ;
  - lanes (M-119, 128, 133, 140) ;
  - V3 (M-145, 153, 157, 172) ;
  - descriptions courtes (M-147, 149, 170, 173) ;
  - revue humaine (M-156, 163, 168) ;
  - M-77/81/82, M-99/101/129, M-190/192, M-189/191, M-79/84, M-167/175, M-155/164.
- **Avec dérive** :
  - M-165, M-171 et M-174 : état du correctif `fix_approval` ;
  - M-178 (`proposed`) contre M-181 : cause de GH-528 ;
  - M-185 et M-196.
- **aidp / PixelHood / _global** :
  - M-71 et M-73 ; M-60, M-68 et M-37 ; M-59, M-67 et M-36 ; M-61 et M-35 ; M-47 et M-51 ; M-46 et M-56 ; M-87 et M-198 ; M-86 et M-199 ;
  - aidp M-42/M-43 et aidp-studio M-64 ;
  - M-20 et M-21 : M-20 n'a pas la mise en garde sur les faux positifs ;
  - M-29 est dépassée par M-24 ;
  - M-70, qui concerne aidp, est rangée dans PixelHood.
- **`_inbox`** : les 2 notes LDtk sont des doublons de `PixelHood/notes/tooling/` et sont toujours listées dans `__inbox.md`. Leur promotion vers `_global` (H12) n'a pas été faite.
- **`_global`** : les tableaux de réduction de frames sont copiés 4 fois, et le dash, le bob et l'idle du slime 2 fois. Ils concordent aujourd'hui, mais risquent de diverger.

## 5. Décisions à prendre par l'utilisateur
1. Description d'animation PixelLab : courte ou cinématique (H7).
2. Terminal intégré : PTY ou pas de PTY (H4).
3. Chemin canonique du projet Unity, et exception pour C: (H5).
4. Plafond de couleurs par personnage : 16 ou 24.
5. Décision D4 : portée de saut de 11,4 ou canon 23. Elle conditionne la refonte des verrous (H10, H11, H14).

---

## 6. Résolution (2026-11-24)

Décisions de l'utilisateur appliquées au vault :

| # | Sujet | Décision |
|---|---|---|
| 1 | Description d'animation PixelLab | Courte et simple |
| 2 | Terminal intégré | ConPTY + alacritty + egui (M-78) ; M-160 archivée |
| 3 | Disques | Projets Unity sur `C:\UNITY_PROJECT\PixelHood` (+ `_lane_dev`, `_lane_bug`), exception assumée ; tout le reste sur D: |
| 4 | Couleurs max | Par taille : 16 px ≤ 8 ; 24-32 px 8-16 ; 48-64 px ≤ 24 ; tileset ≤ 32 |
| 5 | D4 portée de saut | 11,4 retenu ; verrous recalculés (double saut en hauteur 8,2-11 ; dash 14,7-16 ; mur franchissable ≤ 5) |
| 6 | Sous-agents | Haiku low lit/cherche/git/surveille ; Sonnet écrit |
| 7 | PR / merge | Créer la PR et merger quand tout est vert, sans redemander |
| 8 | Après merge | Ni rebuild ni redémarrage sans demande ; le signaler |
| 9 | `keep_first_frame` | false partout |
| 10 | Tests Unity | Lane test = Editor ouvert + pont fichier ; lanes dev/bug = batchmode |
| 11 | Conventions code PixelHood | `_global` prime ; singleton/arbo PixelHood = legacy à ne pas étendre ; exception Shader Graph conservée (M-85) |
| 12 | `?.` sur objet Unity | Bloquant si destructible, majeur sinon |
| 13 | Correction pixel-art | Après approbation humaine, tous les défauts majeurs en une passe |
| 14 | Cadence capacités | Onboarding ≤ 5 min ; 1re majeure 15-30 min ; puis 1-2 h |
| 15 | Passages | 4×3 confortable, 3×2 serré |
| 16 | Torches | Feu 4-8 × 60-80 ms ; eau/lave 3-6 × 120-200 ms |
| 17 | Agents Claude de dev | `~/.claude/agents` (hors repo) |
| 18 | Smears | 1 arme légère, 2-3 arme lourde / chargée |
| 19 | Palette ennemi | 3-4 teintes dominantes, total selon la grille |
| 20 | Ennemis par salle | Plateforme 0-2 + hazards ; salle de capacité 0 |
| 21 | Retour au boss | ≤ 30 s visé, 45 s max |
| 22 | PPU PixelHood | 16 partout (caméra 60 × 33,75 cellules) |

Plus les corrections factuelles (LDtk `px`, clés `ItemType`, `ParoiLisse`, ordre Ctrl+S, M-54, M-44…), les incohérences internes `_global`, et la fusion des doublons (mémoires archivées dans `_archive/` avec « remplacée par M-x »).

Restent hors vault (code, non modifié) :
- `skill/templates/art-produce.yaml:147` demande encore une description « cinematic » (contraire à la décision 1).
- `skill/templates/dev-aidp.yaml:240` lance `refix` en Haiku (contraire à la décision 6).
- Les index générés (`_*.md`, `__inbox.md`) ne seront à jour qu'au prochain run d'aidp ; leur contradiction interne « éditable / écrasée » est un défaut du générateur.
