---
type: note
domain: unity
tags: [aseprite, import, sprite]
agents: []
status: active
importance: 0.7
updated: 2026-11-25
source: run:20261125-140120-89dc
---
# Importeur Aseprite Unity : le sprite est rogné à la boîte opaque

## Règle
En mode Animated Sprite, `com.unity.2d.aseprite` compacte les images avec `ImagePacker.Pack`, qui rogne à la boîte opaque : `sprite.rect` peut être plus petit que le canevas (`spritePadding` ne rend pas le canevas). Pour garder le canevas exact : mode Sprite Sheet et un `SpriteRect` posé via `ISpriteEditorDataProvider`.
## Attention
Le rect est exprimé dans la texture compactée : il dépend de la boîte opaque et doit être recalé après un ré-export.
## Vérification
Comparer les pixels du rect au PNG du canevas.

## Evidence
- 2026-11-25 run:20261125-140120-89dc: GH-624 / PR #632 : canevas 24×32 importé en 19×32 ; Sprite Sheet rect (1,4,24,32), 0 pixel différent.
