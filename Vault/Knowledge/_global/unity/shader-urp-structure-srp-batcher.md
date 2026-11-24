---
type: note
domain: unity
tags: [shader, urp, srp-batcher, hlsl, passes]
agents: [unity-issue-implementer, unity-pr-reviewer, unity-review-fixer]
status: active
importance: 0.7
updated: 2026-11-24
source: skill:unity-shader-hlsl
---

# Shaders URP : structure, passes et compatibilité SRP Batcher

## Avant d'écrire un shader

Identifier le pipeline : le manifeste (`Packages/manifest.json`) contient `com.unity.render-pipelines.universal` (URP), `...high-definition` (HDRP) ou aucun des deux (Built-in). Un shader écrit pour un autre pipeline s'affiche en rose. Vérifier aussi la version d'Unity et du package (les includes changent entre versions majeures), les cibles (mobile ou WebGL imposent `half`, peu de variantes, peu de textures) et un shader voisin du projet dont les conventions gagnent. Si un Shader Graph existe pour un effet comparable, préférer un graphe avec un Custom Function node pour le HLSL, sauf si le projet centralise ses shaders dans un gestionnaire dédié (ex. PixelHood : fxManager, M-85).

## Règles non négociables

1. `HLSLPROGRAM`, jamais `CGPROGRAM` en URP/HDRP ; includes du pipeline (`Core.hlsl`) ; `UnityCG.cginc` seulement en Built-in.
2. **SRP Batcher** : toutes les propriétés du material dans un seul `CBUFFER_START(UnityPerMaterial)` ... `CBUFFER_END`, **identique dans chaque pass**. Les textures restent hors du CBUFFER (`TEXTURE2D` + `SAMPLER`), leurs `_ST` / `_TexelSize` dedans.
3. Zéro magic number : valeur réglable = propriété (`[Header]`, `Range`, `[Toggle]`, `[NoScaleOffset]`) ; constante mathématique = `#define` ou `static const` nommée.
4. Passes complètes pour un opaque URP : `UniversalForward`, `ShadowCaster`, `DepthOnly`, `DepthNormals` (sinon ombres, SSAO et depth prepass le perdent).
5. HDRP : ne pas écrire de pass à la main ; utiliser Shader Graph + Custom Function ou un Fullscreen / Custom Pass.

## Structure d'un shader URP

Un shader URP se compose de : `Properties`, `SubShader` avec Tags (`RenderType`, `RenderPipeline = "UniversalPipeline"`, `Queue`), un `HLSLINCLUDE` qui porte le CBUFFER et les textures partagés (garantit un layout identique dans toutes les passes), une pass `ForwardLit` (`LightMode = UniversalForward`) avec structs `Attributes` et `Varyings`, et les passes d'ombre et de profondeur. Un transparent utilise `Blend SrcAlpha OneMinusSrcAlpha`, `ZWrite Off`, sans `ShadowCaster` ni `DepthOnly`. Nom du shader : `"<Projet>/<Catégorie>/<Nom>"` ; fichiers dans `Assets/_Project/Shaders/<Catégorie>/`, includes partagés dans `Shaders/Includes/` avec garde d'inclusion.

## Nommage

Propriétés `_PascalCase` (`[MainTexture] _BaseMap`, `[MainColor] _BaseColor`), suffixes d'espace `positionOS`, `positionWS`, `positionCS`, `normalWS`, `viewDirWS`. Fonctions PascalCase, `#define` et keywords en `_UPPER_CASE`. Un commentaire d'en-tête par shader : rôle, pipeline, passes, keywords.

## Lien avec le C#

- `Shader.PropertyToID("_BaseColor")` en `static readonly int` dans une classe de constantes.
- `renderer.sharedMaterial` pour lire ; `renderer.material` crée une instance (fuite si non détruite) : seulement pour une instance par objet voulue, créée une fois et libérée dans `OnDestroy`.
- Avec SRP Batcher actif, pas de `MaterialPropertyBlock` : il casse le batching ; préférer des materials distincts.
- `Shader.Find` interdit au runtime (le shader peut être retiré du build) : référence sérialisée.

## Shader Graph : Custom Function

Sauf si le projet centralise ses shaders dans un gestionnaire dédié (ex. PixelHood : fxManager, M-85), auquel cas pas de Shader Graph.

Mode File avec un `.hlsl`. La fonction se termine par `_float` ou `_half`, retourne `void`, sorties en paramètres `out`. Protéger le code absent du preview avec `#ifdef SHADERGRAPH_PREVIEW`.

## Red flags

`CGPROGRAM`, `UnityCG.cginc`, `fixed4` ou `tex2D` dans un shader URP ; propriété hors de `UnityPerMaterial` ; CBUFFER différent selon la pass ; `MaterialPropertyBlock` sur renderer SRP Batcher ; littéral `0.5`, `2.2`, `"_BaseMap"` répété.
