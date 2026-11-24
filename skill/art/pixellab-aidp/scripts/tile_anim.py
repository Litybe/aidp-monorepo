#!/usr/bin/env python3
r"""Seamless tile animation helpers (Pillow). Free, deterministic, no API call.

  tile_anim.py scroll <tile.png> <out_dir> --dx 1 --dy 0 --frames 16
      Toroidal scroll: each frame is the tile shifted with wrap-around, so every
      frame stays seamless. For a perfect loop use frames = tile_size / |d|.
  tile_anim.py cycle <tile.png> <out_dir> --colors "#a,#b,#c" [--frames N]
      Palette cycling: pixels of each listed colour take the next colour of the
      list on every frame (water shimmer, lava glow). Default frames = len(colors).
  tile_anim.py mosaic <tile.png> <out.png> --n 3
      Repeat the tile n x n (seam check, or AI animation input).
  tile_anim.py center <frames_dir|frame.png> <out_dir> --n 3
      Crop the centre cell of n x n mosaics (after AI animation of a mosaic).

Outputs frame_NNN.png and strip.png (horizontal) in out_dir.
"""
import argparse, glob, os, sys
from PIL import Image


def save_frames(frames, out):
    os.makedirs(out, exist_ok=True)
    for i, f in enumerate(frames):
        f.save(os.path.join(out, f"frame_{i:03d}.png"))
    w, h = frames[0].size
    strip = Image.new("RGBA", (w * len(frames), h), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        strip.paste(f, (i * w, 0))
    strip.save(os.path.join(out, "strip.png"))
    print(f"{len(frames)} frames {w}x{h} -> {out}")


def scroll(img, dx, dy, n):
    w, h = img.size
    frames = []
    for i in range(n):
        ox, oy = (i * dx) % w, (i * dy) % h
        f = Image.new("RGBA", (w, h))
        for tx in (0, -w):
            for ty in (0, -h):
                f.paste(img, (ox + tx, oy + ty))
        frames.append(f)
    return frames


def hex2rgba(s):
    s = s.strip().lstrip("#")
    if len(s) == 6:
        s += "ff"
    return tuple(int(s[i:i + 2], 16) for i in (0, 2, 4, 6))


def cycle(img, colors, n):
    cols = [hex2rgba(c) for c in colors]
    px = list(img.get_flattened_data() if hasattr(img, "get_flattened_data") else img.getdata())
    idx = [cols.index(p) if p in cols else -1 for p in px]
    if all(i < 0 for i in idx):
        sys.exit("none of the given colours occur in the tile (compare with exact #RRGGBB values)")
    frames = []
    for k in range(n):
        f = Image.new("RGBA", img.size)
        f.putdata([cols[(i + k) % len(cols)] if i >= 0 else p for p, i in zip(px, idx)])
        frames.append(f)
    return frames


def mosaic(img, n):
    w, h = img.size
    m = Image.new("RGBA", (w * n, h * n))
    for x in range(n):
        for y in range(n):
            m.paste(img, (x * w, y * h))
    return m


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("scroll"); s.add_argument("tile"); s.add_argument("out")
    s.add_argument("--dx", type=int, default=1); s.add_argument("--dy", type=int, default=0)
    s.add_argument("--frames", type=int, default=0)
    c = sub.add_parser("cycle"); c.add_argument("tile"); c.add_argument("out")
    c.add_argument("--colors", required=True); c.add_argument("--frames", type=int, default=0)
    m = sub.add_parser("mosaic"); m.add_argument("tile"); m.add_argument("out"); m.add_argument("--n", type=int, default=3)
    t = sub.add_parser("center"); t.add_argument("src"); t.add_argument("out"); t.add_argument("--n", type=int, default=3)
    a = ap.parse_args()

    if a.cmd == "scroll":
        img = Image.open(a.tile).convert("RGBA")
        step = max(abs(a.dx), abs(a.dy)) or 1
        n = a.frames or max(img.size) // step
        save_frames(scroll(img, a.dx, a.dy, n), a.out)
    elif a.cmd == "cycle":
        img = Image.open(a.tile).convert("RGBA")
        cols = [x for x in a.colors.split(",") if x.strip()]
        save_frames(cycle(img, cols, a.frames or len(cols)), a.out)
    elif a.cmd == "mosaic":
        mosaic(Image.open(a.tile).convert("RGBA"), a.n).save(a.out)
        print(f"mosaic {a.n}x{a.n} -> {a.out}")
    elif a.cmd == "center":
        files = sorted(glob.glob(os.path.join(a.src, "*.png"))) if os.path.isdir(a.src) else [a.src]
        files = [f for f in files if os.path.basename(f) != "strip.png"]
        frames = []
        for f in files:
            im = Image.open(f).convert("RGBA")
            w, h = im.size[0] // a.n, im.size[1] // a.n
            k = a.n // 2
            frames.append(im.crop((k * w, k * h, (k + 1) * w, (k + 1) * h)))
        save_frames(frames, a.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
