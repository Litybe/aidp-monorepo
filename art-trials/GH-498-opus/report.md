# GH-498 — Garance ladder animation, Pixellab-only trial (Opus)

Issue: Litybe/PixelHood#498. Scope: Pixellab MCP tools + reference image only. No aidp, no Aseprite, no hand-drawn pixels, no repo writes.

## Result in one line
**Rough draft only.** Palette, size, alpha and black-pixel criteria pass. The climbing motion, the 2x2 pompom, the hood-tip anchor and the "seen from behind on an 8 px ladder" pose fail. Not shippable without hand cleanup.

## Balance
| | generations_remaining |
|---|---|
| before | 1391.90 |
| after | 1382.90 |
| **spent** | **9.0** (budget 10) |

My own jobs account for 8.0. The extra 1.0 is a second run of `climbDown`. The first run (job 796ce46f) completed, then the server queued another one on its own (job cdaf7b93, new frame set 4151a4c8). I did not submit it. It was probably billed: worth raising with Pixellab.

## Pixellab calls
| # | Tool | Key params | Job / id | Cost |
|---|---|---|---|---|
| 1 | `get_balance` | | | 0 |
| 2 | `remove_background` | `upload:8fc4809b…` (ref.png, 23x32, opaque grey noisy backdrop), simple | 3e81af6f-8373-4ef3-b1f1-d33ce79b41e0 | 1 |
| 3 | `create_character` | refused: `job:` scheme not accepted for reference_image_url | — | 0 |
| 4 | `create_character` | refused: v3 reference must be 32-256 px per side (23x32) | — | 0 |
| 5 | `create_character` | mode=v3, view=side, n_directions=4, size=32, reference_image_url=`upload:ecd5a2f2…` (bg-removed ref), outline=lineless, description = Garance with the issue's colours (hood E64539, shade 7D3833, hair F5FFE8, skin FFC2A1, body 21181B, gold pompom, cape) | character **6c2646ca-2684-4e66-be73-1d25c3e0aaff** (job bf0508f8) | 1 |
| 6 | `animate_character` | v3, north, `climbUp`, 6 fr, keep_first_frame=false, palette=Rosy-42 (42) | 3843e3f2 (group 1ca022c3) | 1 |
| 7 | `animate_character` | v3, north, `climbDown`, 6 fr, palette Rosy-42 | 796ce46f (group 57fc235b) | 1 |
| 8 | `animate_character` | v3, north, `ladderIdle`, 4 fr, palette Rosy-42 | 5b32813e (group f982b733) | 1 |
| 9 | `animate_character` | retry, v3, north, `climbUp_v2`, 6 fr, palette = 8 issue colours (21181b, 7d3833, e64539, f5ffe8, ffc2a1, ffae70, ffee83, a3a7c2) | a4660146 (group 40588470) | 1 |
| 10 | `animate_character` | retry, `climbDown_v2`, 6 fr, same 8-colour palette | 8fef56eb (group 5ce464e8) | 1 |
| 11 | `animate_character` | retry, `ladderIdle_v2`, 4 fr, same 8-colour palette | a844176e (group 7d60e668) | 1 |
| — | (server) | second `climbDown` run, not submitted by me | cdaf7b93 | ~1 |
| 12-14 | `pixelart_workbench split` | light strips into animations | 46c8f018 / 94f3c9d7 / e3c08ecf | 0 |
| 15-17 | `pixelart_workbench edit map_colors` | Dark: E64539>3A3F5E, 7D3833>14182E, FFEE83>CC2F7B | fe0482dc / 616d6aae / 0fd97949 | 0 |
| 18-20 | `pixelart_workbench score` | climbUp 99.1, ladderIdle 100, climbDown 94.1 (holes -5) | | 0 |
| 21 | `get_balance` | | | 0 |

Every `animate_character` receipt said `cost: 1 generation` on a 48x48 canvas.

`reduce_colors` was **not** needed. Passing `palette` to v3 `animate_character` gave frames that are 100 % in-palette:
- v1 used the full Rosy-42, and the hood snapped to pink `#ff5277`.
- v2 used the 8-colour subset from the issue and got the exact hood colour `#e64539`.

Workbench `lint` refuses multi-frame inputs, so I used `score` instead. My own pixel checks are below.

## Process notes
- **Reference background.** ref.png has an opaque grey noisy background (no alpha). I ran `remove_background` (1 gen) so v3 would not keep the backdrop, and uploaded files with `pixellab_api.py upload`.
- **Character.** v3 stored it at 24x32 (from the 23x32 ref with size=32). North is the back view. Rotations are in `raw/rotations_char/`.
- **v1 animations unusable** (see `raw/v1_preview_x4_firstdelivery.png`): no readable arms, `ladderIdle` drew the ladder rails into the sprite, `climbDown` grew a stalk on the hood, and the hood was pink. I retried each tag exactly once (v2), describing the arms and leaving out the word "ladder". v2 is the delivered set.
- **Fit to 32x32.** One fixed crop box (x 8-39, y 8-39 of the 48x48 canvas) for **all** tags, so they share the anchor. Lost: 5 hood pixels on the top row of climbDown frames 4 and 5 (the hood tip reaches y=7); no other pixel. Plain PIL crop, nothing redrawn.
- **`ladderIdle`.** v3 needs at least 4 frames, so I generated 4 and kept frames **1 and 4** (both have the arms arched over the head). Every pair of frames differs by 90-187 px, so no pair gives a 1 px breathing motion.
- **Dark form.** Exact `map_colors` in `pixelart_workbench` (Pixellab, free). Checked pixel for pixel: dark equals the mapped light, 0 mismatches.
  - Unchanged, because the issue gives no Dark value: hair and hands `#F5FFE8`, legs `#A3A7C2`, one `#FFAE70`.
  - In climbDown the feet and hands use `#FFEE83`, so they turn `#CC2F7B` pink in Dark.
- **GIFs.** `*_pixellab_100ms.gif` come from the workbench, which exports at 100 ms; I found no option to change the timing. `*_83ms.gif` are the same frames re-timed to 83 ms with PIL (timing only).

## Checks vs issue criteria
| CA | Status | Evidence |
|---|---|---|
| CA-1 32x32, 14 frames | **partial** | Every frame is 32x32; 6+2+6 = 14. No `.aseprite` made (out of scope here). |
| CA-2 tags / 83 ms | **n/a** | No .aseprite. Files are named per tag; 83 ms GIFs provided. |
| CA-3 palette / alpha / orphan | **pass / pass / fail** | 0 pixels off Rosy-42 and 0 partial alpha, both forms. Isolated pixels (no same-colour 4-neighbour), summed over frames: climbUp 36, ladderIdle 8, climbDown 48. |
| CA-4 pompom 2x2, no #000000 | **fail / pass** | 0 pure black. The pompom is 1-2 px, so there is no 2x2 `#FFEE83` in climbUp or ladderIdle. climbDown frames 2-6 contain a 2x2 only because the feet are `#FFEE83`. Same in Dark with `#CC2F7B`. |
| CA-5 hood tip ±1 px in x | **fail** | Hood-top x per frame: climbUp 15, 14.5, 14.5, 15, 16.5, 19 (steps 0.5, 0, 0.5, 1.5, 2.5; loop seam 4.0). climbDown 15.5, 16, 15.5, 14.5, 16, 17.5 (seam 2.0). ladderIdle 0. Hood-top y moves 7-11 px over the cycle (the whole body bobs). |
| CA-6 cape flat, pompom lags, no black outline | **partial** | No black outline: lineless, the silhouette holds by `#7D3833` / `#14182E`. The cape is a flaring bell-shaped dress, not flat on the back. The pompom lag does not read at this size. |
| CA-7 unity_validate | **n/a** | Needs Aseprite files, out of scope. |

## Honest quality assessment
- **vs ref.png:**
  - Colours follow the canon (hood E64539, not the ref's #FD3150).
  - The back view loses everything that identifies Garance from the front: face, hair framing, black body. From behind she is a red bell with a pointed hood.
  - The black body `#21181B` is gone entirely from the animations: v3 dropped it.
  - The pointed hood with the gold tip does read, and the proportions match the ref (big head, small body).
- **climbUp (v2):**
  - Frames 1-4 show one arm raised in cream and the legs stepping, so it reads as climbing for half the loop.
  - Frames 5-6 turn her to a 3/4 right profile with no arms, so the loop pops (4 px jump in hood x at the seam).
  - There is no 1 px rise per frame: the body bobs up about 7 px and back.
- **ladderIdle (v2):**
  - Both arms are arched over the head with the hands joined, much narrower than the rails of an 8 px ladder. It reads as "hands up" more than "hanging on rails".
  - The two kept frames differ by 100 px, so it flickers instead of breathing.
- **climbDown (v2)**, the weakest of the three:
  - Frame 1 is the hood-forward pose from the rotation.
  - In frames 3-6 the arms are spread sideways like a dance, not gripping rails.
  - The hood tip turns into a ball on top.
- **Dark:** the recolour is exact, but on `#21181B` the navy body nearly disappears (silhouette too dark), while the cream arms and hair stay bright.
- **Workbench scores** (99/100/94) only measure pixel discipline (few colours, clean clusters), not whether the pose is right.

## What failed
- v3 refuses a reference under 32 px per side and refuses `job:` URLs. Fixed with size=32 and a re-upload.
- v1 of all three tags was unusable (pink hood, ladder drawn in, stalk on the hood).
- The animation itself: v3 does not produce a believable back-view ladder climb for this 24x32 character. The cape hides the arms in the north rotation, so v3 invents them differently in each frame. Anchor, pompom size and loop seam need hand cleanup, which is outside this Pixellab-only trial.
- One server-side re-run of climbDown that I did not request, about 1 gen.

## Files
- `light/<tag>/<tag>_N.png` and `dark/<tag>/<tag>_N.png`: final 32x32 frames.
- `light|dark/<tag>_strip_x1.png`, `_strip_x4.png`, `_strip_x4_bg21181B.png`.
- `light|dark/<tag>_83ms.gif`, `<tag>_pixellab_100ms.gif`.
- `raw/`: every downloaded Pixellab frame (48x48), plus:
  - v1: `climbUp`, `ladderIdle`, `climbDown` (the server re-run);
  - v2: `*_v2`;
  - `rotations_char/`, `ref_nobg_pixellab.png`, and the v1/v2 previews.
- `work/`: intermediate files and `build.py` (crop/strip/GIF script).
