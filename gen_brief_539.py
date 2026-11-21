import json, os
os.chdir(r"D:/AIDP/Vault/Pipelines/PixelHood/GH-539/20261120-144112-c6b0/brief")
bal = """credits: $0.00
generations_remaining: 1084.75
generations_used: 915.25
generations_total: 2000
subscription: active (Tier 1: Pixel Apprentice)
generations_reset: 2026-12-05"""
json.dump({"balanceBefore": bal, "balanceAfter": bal, "generations": 0, "jobs": [], "recordedAt": "2026-11-20T14:45:00+01:00"}, open("pixellab-usage.json", "w"), indent=2)
CID = "43350fa3-b6bb-4e52-8b85-afb09ebfc300"
EAST = "https://backblaze.pixellab.ai/file/pixellab-characters/19fe65e6-cce5-43d7-891b-a6716fd6459c/43350fa3-b6bb-4e52-8b85-afb09ebfc300/rotations/east.png?t=1795164980"
STYLE = " Static camera, completely locked-off shot. Maintain the crisp 2D pixel art aesthetic, thick outlines, flat colors, and the strict original perspective throughout the entire fluid animation."
SAME = " The fox stays centered and faces right the whole time."
anims = [
 ("jump_tell", 4, 3, [167], "The thin rust-red fox in side profile facing right crouches low, its stitched belly scraping the ground, hind legs coiled and tail raised stiffly behind it, head lowered between the front legs." + SAME + STYLE, "Ecrasement, ventre au sol, ancre stable"),
 ("jump", 4, 3, [150], "The thin rust-red fox in side profile facing right leaps forward and upward, body stretched long in the air, front legs reaching out ahead and hind legs extended behind, stiff tail trailing." + SAME + STYLE, "Elan, apex, extension; sans sol"),
 ("land", 4, 3, [233], "The thin rust-red fox in side profile facing right lands heavily, its belly hitting the ground and legs splaying, then slowly pushes itself up to a low standing stance, tail stiff." + SAME + STYLE, "Impact lourd puis releve"),
 ("bite", 4, 3, [175, 175, 100], "The thin rust-red fox in side profile facing right stands planted with its feet still, throws its head back with the jaws wide open, then snaps its head forward and down in a quick bite." + SAME + STYLE, "Tell 2 frames (tete en arriere, gueule ouverte), coup 1 frame"),
 ("death", 4, 4, [200], "The thin rust-red fox in side profile facing right slumps down, legs folding beneath it, collapsing onto its side and lying completely still with the head resting on the ground." + SAME + STYLE, "Affaissement sur le flanc, immobile en derniere frame"),
]
plan = {
 "ref_image": "character:%s:east" % CID, "ref_image_url": EAST, "character_id": CID, "character_reused": True,
 "body_type": "quadruped", "template": "dog", "view": "side",
 "size": "48x32 (existing character canvas); figure ~26x12 px; fixed crop without rescale to 32x24 via anim_fit.py fit",
 "pose": "thin fox standing on four legs, head low, sagging stitched belly",
 "palette": "Rosy 42", "palette_name": "Rosy 42",
 "post": "reduce_colors Rosy 42 (all frames of an animation in ONE call, 0.1) then anim_fit",
 "animations": [
  {"tag": t, "direction": "east", "frame_count": n, "delivered_frames": d, "keep_first_frame": True, "description": desc,
   "tool": "animate_character", "mode": "v3", "custom_start_frame_url": EAST, "seed": 539000 + i,
   "durations_ms": du, "est_cost_generations": 1.7}
  for i, (t, n, d, du, desc, _) in enumerate(anims)],
}
brief = {
 "asset_kind": "character_animation", "issue": 539,
 "use": "Ennemi Renard empierre (E-B1-04), plateformer 2D side, decor sombre de la Lisiere (B1)",
 "view": "side, facing right (East; West = flipX in Unity)", "canvas": "32x24",
 "palette": "Rosy 42 (Assets/Sprites/palette_rosy42.gpl)",
 "ramps": {"fourrure": ["#7D3833", "#AB5130", "#BD6A62"], "ventre_queue": ["#DFE0E8"], "fil": ["#A3A7C2"], "pierres": ["#404973", "#686F99"], "contour": ["#1B1F21"]},
 "forbidden_colors": ["#E64539", "#21181B", "#FF5277", "#FF8933"],
 "light": "top-left", "outline": "1 px #1B1F21, constant, same as renard_idle",
 "color_budget": "<= 12 colours, >= 90% of opaque pixels in the 8 sheet colours",
 "silhouette": "low thin fox, sagging stitched belly, stiff tail, torn left ear, stone plates on back; focal = stitched belly + jaws",
 "animation_plan": {
  "jump_tell": [{"f": 1, "pose": "standing low (idle)", "ms": 167}, {"f": 2, "pose": "crouch, belly on ground, tail raised", "ms": 167}, {"f": 3, "pose": "max squash, hind legs gathered", "ms": 167}],
  "jump": [{"f": 1, "pose": "push-off, body stretched", "ms": 150}, {"f": 2, "pose": "apex, front legs reaching", "ms": 150}, {"f": 3, "pose": "descent, legs forward", "ms": 150}],
  "land": [{"f": 1, "pose": "impact, belly down, legs splayed", "ms": 233}, {"f": 2, "pose": "squashed, small rebound", "ms": 233}, {"f": 3, "pose": "slow rise", "ms": 233}],
  "bite": [{"f": 1, "pose": "head back, jaws open (bite_tell)", "ms": 175}, {"f": 2, "pose": "tell held, max recoil (bite_tell)", "ms": 175}, {"f": 3, "pose": "head snapped forward (bite_hit)", "ms": 100}],
  "death": [{"f": 1, "pose": "hit, knees buckle", "ms": 200}, {"f": 2, "pose": "forward slump", "ms": 200}, {"f": 3, "pose": "tipping onto flank", "ms": 200}, {"f": 4, "pose": "down, still", "ms": 200}]},
 "tags": "forward; one-shot (repeat 1); bite sub-tags bite_tell 1-2, bite_hit 3. Extra frame (4->3) dropped in Aseprite (never redrawn).",
 "pixellab_plan": plan,
 "cost": {"per_animation_estimate": 1.7, "total_estimate": 8.5, "basis": "#567: animate 5.1 for 3 anims", "max_cost": 15,
          "reserve_correction_loop": 5, "fits": True, "note": "8.5 + 5 reserve = 13.5 <= 15; reserve = 1 edit_image_pro_flash"},
 "acceptance": ["CA-1..CA-7 of the issue", "100% Rosy 42, alpha 0/255", "workbench score >= 85 per animation",
                "anim_fit no flag (frozen, over_amplitude, anchor_moves, duplicate_frames, touches_top, loop_jump)",
                "fox faces right on every frame; standing height frame 1 = idle +-2 px",
                "Pixellab render delivered as is, no manual redraw (M-32)"],
 "reference": None, "balance_before": 1084.75,
}
json.dump(brief, open("brief.json", "w"), indent=2, ensure_ascii=False)
rows = "\n".join("| %s | %s->%s | %s | %s | %s |" % (a["tag"], a["frame_count"], a["delivered_frames"], a["durations_ms"], a["seed"], anims[i][5]) for i, a in enumerate(plan["animations"]))
prompts = "\n\n".join("**%s**\n> %s" % (a["tag"], a["description"]) for a in plan["animations"])
md = """---
aidp: artifact
stage: brief
title: Brief art Renard empierre - bond, morsure, mort (GH-539)
tags: [aidp/artifact, art/brief]
---

# Brief art - Renard empierre (GH-539)

Canvas 32x24, side view, East (West = flipX), Rosy 42, top-left light, 1 px outline `#1B1F21`. Character `%s` reused (no creation). Budget: 5 anims ~ 8.5 gen + 5 reserve (1 `edit_image_pro_flash`) <= 15. Balance 1084.75.

## Palette
Fur `#7D3833` / `#AB5130` / `#BD6A62` - belly/tail `#DFE0E8` - thread `#A3A7C2` - stones `#404973` / `#686F99` - outline `#1B1F21`. Forbidden: `#E64539 #21181B #FF5277 #FF8933`.

## Pixellab plan
`animate_character(mode="v3", directions=["east"], custom_start_frame_url=East rotation, frame_count=4, keep_first_frame=true, palette Rosy 42)`, then `reduce_colors`, fixed crop 48x32 -> 32x24 (`anim_fit.py fit`), Aseprite import, drop the extra frame.

| Tag | Frames | ms | Seed | Intent |
|---|---|---|---|---|
%s

## Descriptions
%s

## Acceptance
Issue CA-1..7, score >= 85, `anim_fit` no flag, Pixellab render delivered as is (M-32).
""" % (CID, rows, prompts)
open("art-brief.md", "w", encoding="utf-8").write(md)
d = r"D:\AIDP\Vault\Pipelines\PixelHood\GH-539\20261120-144112-c6b0\brief"
reply = {"status": "completed",
 "summary": "Brief written: 5 East animations (jump_tell, jump, land, bite, death) via animate_character v3 on existing character 43350fa3, est. 8.5 gen + 5 reserve within max_cost 15. No paid call made.",
 "outputs": {k: d + "\\" + k for k in ["brief.json", "art-brief.md", "pixellab-usage.json"]},
 "signals": {"generations_planned": 8.5, "reserve": 5},
 "skills_loaded": [
  {"name": "pixellab", "applied_rule": "v3 only; reuse existing character; East rotation as start frame"},
  {"name": "pixel-art", "applied_rule": "brief before drawing; imposed format (32x24) is law"},
  {"name": "pixel-palette", "applied_rule": "ramps per material from the imposed Rosy 42, no extra colours"},
  {"name": "pixel-animation", "applied_rule": "pose-by-pose plan with variable ms and holds"},
  {"name": "pixel-character", "applied_rule": "side view facing right, frame 1 neutral pose, feet anchor line"},
  {"name": "pixel-tileset", "applied_rule": "checked: no tile work, single-sprite animations only"}],
 "assumptions": [
  {"choice": "Keep the existing 48x32 character, crop frames to 32x24 without rescale", "reason": "issue says reuse; figure ~26x12 fits", "rejected_alternative": "recreate character at size 40 (10 gen)"},
  {"choice": "Seeds 539000-539004, ~1.7 gen per animation", "reason": "estimate from #567 cost note", "rejected_alternative": "unseeded calls"}],
 "follow_ups": ["Check per-animation cost on the submission receipt before the next call."],
 "ask_user_questions": [], "scope_violations": []}
open("reply.md", "w", encoding="utf-8").write("```json\n" + json.dumps(reply, indent=2) + "\n```\n")
