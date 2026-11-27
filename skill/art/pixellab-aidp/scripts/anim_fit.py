#!/usr/bin/env python3
r"""Fit AI animation frames to an imposed canvas and measure the hard constraints (Pillow).
Free, deterministic, no API call. Never redraws a pixel: one identical crop for every frame.

  anim_fit.py fit <frame0.png> <frame1.png> ... --size 32x32 --out <dir>
              [--feet-row 31] [--palette rosy-42.json|.hex|"#a,#b"] [--ms 150] [--scale 8]
              [--max-colors 16] [--max-dy 1] [--anchor-rows 3]
      Pixellab stores animation frames on a canvas larger than the sprite (32 px -> 40/44/48).
      Crops all frames with ONE box (union bbox centred in x, lowest opaque row on --feet-row),
      writes frame_NNN.png, idle_sheet.png (horizontal, no padding), idle.gif, report.json.
      Exit 2 when the union bbox does not fit the canvas (nothing is cut silently).
  anim_fit.py measure <sheet.png> --frame 32x32 [same options]
      Measure an existing horizontal sheet only.

report.json: size, colors, off_palette, partial_alpha, pure_black, bbox[], top_dy_max,
px_changed[] (i -> i+1, last = loop seam), distinct_frames, anchor_rows_identical, flags[].
Flags: too_many_colors, off_palette, partial_alpha, frozen (a transition changes < 1% of the
opaque pixels), over_amplitude (top of bbox moves more than --max-dy), anchor_moves,
duplicate_frames, touches_top (art on row 0), loop_jump (seam change > 1.5x the largest other).
"""
import argparse, json, os, sys, warnings
from PIL import Image

warnings.simplefilter("ignore", DeprecationWarning)  # Image.getdata, still fine before Pillow 14


def load_palette(spec):
    if not spec:
        return None
    if os.path.exists(spec):
        txt = open(spec, encoding="utf-8").read()
        if spec.endswith(".json"):
            items = json.loads(txt)["colors"]
        else:  # .hex (one colour per line) or .gpl (r g b name)
            items = []
            for ln in txt.splitlines():
                p = ln.split()
                if len(p) >= 3 and all(x.isdigit() for x in p[:3]):
                    items.append("%02x%02x%02x" % tuple(int(x) for x in p[:3]))
                elif len(p) == 1 and len(p[0].lstrip("#")) == 6:
                    items.append(p[0])
    else:
        items = spec.split(",")
    out = set()
    for h in items:
        h = h.strip().lstrip("#")
        out.add(tuple(int(h[i:i + 2], 16) for i in (0, 2, 4)))
    return out


def measure(frames, pal, a):
    w, h = frames[0].size
    px = [list(f.getdata()) for f in frames]
    cols = {c[:3] for p in px for c in p if c[3] > 0}
    partial = sum(1 for p in px for c in p if 0 < c[3] < 255)
    bbs = [f.getbbox() for f in frames]
    n = len(frames)
    changed = [sum(1 for x, y in zip(px[i], px[(i + 1) % n]) if x != y) for i in range(n)]
    opaque = max(1, max(sum(1 for c in p if c[3] > 0) for p in px))
    tops = [b[1] for b in bbs if b]
    rows = a.anchor_rows
    anchor = len({f.crop((0, h - rows, w, h)).tobytes() for f in frames}) == 1
    rep = {
        "size": [w, h], "frames": n, "colors": len(cols),
        "off_palette": len(cols - pal) if pal is not None else None,
        "partial_alpha": partial, "pure_black": (0, 0, 0) in cols,
        "bbox": bbs, "top_dy_max": max(tops) - min(tops) if tops else 0,
        "px_changed": changed, "opaque_px": opaque,
        "distinct_frames": len({f.tobytes() for f in frames}),
        "anchor_rows_identical": anchor,
    }
    fl = []
    if a.max_colors and rep["colors"] > a.max_colors: fl.append("too_many_colors")
    if rep["off_palette"]: fl.append("off_palette")
    if partial: fl.append("partial_alpha")
    if min(changed) < 0.01 * opaque: fl.append("frozen")
    if rep["top_dy_max"] > a.max_dy: fl.append("over_amplitude")
    if not anchor: fl.append("anchor_moves")
    if rep["distinct_frames"] < n: fl.append("duplicate_frames")
    if tops and min(tops) == 0: fl.append("touches_top")
    if n > 2 and changed[-1] > 1.5 * max(changed[:-1]): fl.append("loop_jump")
    rep["flags"] = fl
    return rep


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=["fit", "measure"])
    ap.add_argument("inputs", nargs="+")
    ap.add_argument("--size"); ap.add_argument("--frame"); ap.add_argument("--out")
    ap.add_argument("--feet-row", type=int); ap.add_argument("--palette")
    ap.add_argument("--ms", type=int, default=150); ap.add_argument("--scale", type=int, default=8)
    ap.add_argument("--max-colors", type=int, default=0); ap.add_argument("--max-dy", type=int, default=1)
    ap.add_argument("--anchor-rows", type=int, default=3)
    a = ap.parse_args()
    pal = load_palette(a.palette)

    if a.cmd == "measure":
        fw, fh = (int(x) for x in a.frame.lower().split("x"))
        sheet = Image.open(a.inputs[0]).convert("RGBA")
        frames = [sheet.crop((i * fw, 0, i * fw + fw, fh)) for i in range(sheet.width // fw)]
        rep = measure(frames, pal, a)
        print(json.dumps(rep, indent=1))
        return 0

    w, h = (int(x) for x in a.size.lower().split("x"))
    src = [Image.open(p).convert("RGBA") for p in a.inputs]
    if len({f.size for f in src}) != 1:
        sys.exit("frames have different sizes")
    bbs = [f.getbbox() for f in src]
    x0 = min(b[0] for b in bbs); x1 = max(b[2] for b in bbs)
    y0 = min(b[1] for b in bbs); y1 = max(b[3] for b in bbs)
    feet = a.feet_row if a.feet_row is not None else h - 1
    if x1 - x0 > w or y1 - y0 > feet + 1:
        print(json.dumps({"error": "union bbox does not fit", "union": [x0, y0, x1, y1],
                          "needs": [x1 - x0, y1 - y0], "canvas": [w, feet + 1]}))
        return 2
    left = x0 - (w - (x1 - x0)) // 2
    top = y1 - 1 - feet
    box = (left, top, left + w, top + h)
    frames = []
    for f in src:
        c = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        c.paste(f.crop((max(box[0], 0), max(box[1], 0), min(box[2], f.width), min(box[3], f.height))),
                (max(-box[0], 0), max(-box[1], 0)))
        frames.append(c)
    os.makedirs(a.out, exist_ok=True)
    sheet = Image.new("RGBA", (w * len(frames), h), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        f.save(os.path.join(a.out, f"frame_{i:03d}.png")); sheet.paste(f, (i * w, 0))
    sheet.save(os.path.join(a.out, "idle_sheet.png"))
    big = [f.resize((w * a.scale, h * a.scale), Image.NEAREST) for f in frames]
    big[0].save(os.path.join(a.out, "idle.gif"), save_all=True, append_images=big[1:],
                duration=a.ms, loop=0, disposal=2)
    rep = measure(frames, pal, a)
    rep["crop_box"] = box; rep["source_canvas"] = list(src[0].size)
    json.dump(rep, open(os.path.join(a.out, "report.json"), "w"), indent=1)
    print(json.dumps(rep, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
