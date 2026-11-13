---
type: note
domain: unity
tags: [shader, keywords, variants, precision, gpu, compute]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.65
updated: 2026-11-11
source: skill:unity-shader-hlsl
---

# Shaders : keywords et variantes, précision, performance GPU, compute

## Keywords et variantes

Le nombre de variantes est le produit des options de chaque `#pragma` : trois `multi_compile` à deux options donnent 8 variantes par pass, multipliées par les keywords du pipeline.

| Directive | Usage |
|---|---|
| `shader_feature_local` | choix fait sur le material ; variantes inutilisées retirées du build (à préférer) |
| `multi_compile_local` | keyword changé au runtime (`material.EnableKeyword`) ; toutes les variantes gardées |
| `multi_compile` global | seulement pour les keywords du pipeline (ombres, fog) |
| `_fragment` (ex. `multi_compile_fragment`) | quand le vertex ne dépend pas du keyword : divise les variantes vertex |

Toujours `_local` sauf keyword global voulu (limite de 256 keywords globaux). Un booléen constant par material peut rester une branche `if (_UseX > 0.5h)` ; une branche qui change le nombre de textures ou d'interpolateurs devient un keyword. Pas plus d'environ 4 keywords sur un shader mobile. Côté C#, `LocalKeyword` mis en cache plutôt qu'une string.

## Précision

- `half` : couleurs, normales normalisées, direction de vue, facteurs 0-1, UV d'écran, UV d'une petite texture.
- `float` : positions (OS, WS, CS), profondeur, UV de grande texture ou en mouvement, `_Time`, calculs accumulés.
- Suffixe `h` sur les littéraux half (`1.0h`) pour éviter une promotion.
- Jamais `fixed` en SRP. Sur desktop `half` vaut souvent `float` : un bug de précision n'apparaît que sur mobile (plage half : plus ou moins 65504, environ 3 décimales).

## Performance GPU

- Le fragment tourne par pixel : déplacer vers le vertex ce qui varie linéairement (UV animés, fog), dans la limite des interpolateurs (8 à 16 `TEXCOORD`).
- Branche sur uniforme : cohérente et peu chère ; branche sur donnée par pixel : diverge. `[branch]` seulement si les deux côtés sont lourds.
- Boucles à borne constante (`[unroll]` si petite) ; jamais de borne lue dans une texture.
- `discard` / `clip` désactive l'early-Z sur beaucoup de GPU mobiles : réservé à l'alpha test (`Queue = AlphaTest`, propriété `_Cutoff`).
- Regrouper les canaux d'une texture (masque R métal, G AO, B détail) ; pas de dérivées dans une branche divergente.
- Maths : `pow(x,y)` exige x >= 0 sinon NaN ; `normalize` d'un vecteur interpolé avant usage ; pas de division par une valeur pouvant être nulle (`max(d, 1e-4)` nommé).
- L'overdraw (transparents, particules plein écran) domine le coût mobile : réduire la surface, pas seulement le shader.

## Plateformes

`UNITY_UV_STARTS_AT_TOP` et `_ProjectionParams.x` pour le flip des render textures ; `UNITY_REVERSED_Z` avec `LinearEyeDepth` / `Linear01Depth` ; textures de couleur en sRGB, masques et normales en Linear (réglage de l'importeur) ; `UnpackNormal` pour les normal maps ; WebGL / GLES 3 : pas de `StructuredBuffer` en vertex, peu de compute.

## Compute shaders

`numthreads` : produit multiple de 64 (8x8x1 ou 64x1x1), taille en `#define` partagée avec le C#. Garde de bornes obligatoire (`if (any(id.xy >= _Size)) return;`). Écritures concurrentes : `InterlockedAdd`. C# : `FindKernel` une fois, `Dispatch` arrondi au supérieur (`Mathf.CeilToInt`), buffers créés une fois et libérés (`Release()`), `enableRandomWrite = true` avant `Create()`, lecture CPU par `AsyncGPUReadback.Request` (jamais `GetData` en boucle de jeu), `SystemInfo.supportsComputeShaders` vérifié.

## Vérification

La compilation de toutes les variantes utiles se contrôle en batchmode : chercher `Shader error in` dans le log, et idéalement un script d'éditeur qui lit `ShaderUtil.GetShaderMessages`. Le rendu réel et le coût GPU sur appareil restent des actions manuelles.
