"""Planche (6 images agrandies) et GIF d'un scenario filme par com.aidp.playtest. Utilise par `unity_lane.py verify --film`."""
import glob
import os
import shutil

from PIL import Image, ImageChops, ImageDraw

RESULTS = ".aidp/playtest/results"
SHEET_IMAGES = 6
COLUMNS = 2
CELL_WIDTH = 760
MIN_WIDTH, MIN_HEIGHT = 160, 80
MARGIN = 12
THRESHOLD = 24
FRAME_MS = 125


def content_box(images):
    """Zone commune ou l'image differe de sa premiere colonne (fond et sol sont des bandes horizontales)."""
    w, h = images[0].size
    boxes = []
    for im in images:
        plain = im.crop((0, 0, 1, h)).resize((w, h))
        box = ImageChops.difference(im, plain).convert("L").point(lambda v: 255 if v > THRESHOLD else 0).getbbox()
        if box:
            boxes.append(box)
    if not boxes:
        return (0, 0, w, h)
    x0, y0 = min(b[0] for b in boxes) - MARGIN, min(b[1] for b in boxes) - MARGIN
    x1, y1 = max(b[2] for b in boxes) + MARGIN, max(b[3] for b in boxes) + MARGIN
    grow_x, grow_y = max(0, MIN_WIDTH - (x1 - x0)) // 2, max(0, MIN_HEIGHT - (y1 - y0)) // 2
    return (max(0, x0 - grow_x), max(0, y0 - grow_y), min(w, x1 + grow_x), min(h, y1 + grow_y))


def pick(items, count):
    """`count` elements repartis du premier au dernier."""
    if len(items) <= count:
        return items
    return [items[round(i * (len(items) - 1) / (count - 1))] for i in range(count)]


def sheet(images, path):
    box = content_box(images)
    zoom = max(1, CELL_WIDTH // (box[2] - box[0]))
    w, h = (box[2] - box[0]) * zoom, (box[3] - box[1]) * zoom
    rows = -(-len(images) // COLUMNS)
    out = Image.new("RGB", (COLUMNS * w + (COLUMNS - 1) * 8, rows * h + (rows - 1) * 8), "white")
    draw = ImageDraw.Draw(out)
    for i, im in enumerate(images):
        x, y = (i % COLUMNS) * (w + 8), (i // COLUMNS) * (h + 8)
        out.paste(im.crop(box).resize((w, h), Image.NEAREST), (x, y))
        draw.text((x + 6, y + 4), str(i + 1), fill="black", stroke_width=2, stroke_fill="white")
    out.save(path)


def clear(project):
    shutil.rmtree(os.path.join(project, RESULTS), ignore_errors=True)


def collect(project, out):
    """Une entree par scenario filme : la planche montre les captures nommees, sinon des images reparties."""
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    films = []
    for folder in sorted(glob.glob(os.path.join(project, RESULTS, "*", ""))):
        name = os.path.basename(os.path.dirname(folder))
        frames = sorted(glob.glob(os.path.join(folder, "frames", "*.png")))
        named = sorted(glob.glob(os.path.join(folder, "*.png")), key=os.path.getmtime)
        if not frames and not named:
            continue
        shown = pick(named or frames, SHEET_IMAGES)
        film = {"id": name, "sheet": os.path.join(out, name + ".png").replace("\\", "/"), "gif": None,
                "images": [os.path.splitext(os.path.basename(p))[0] for p in shown]}
        sheet([Image.open(p).convert("RGB") for p in shown], film["sheet"])
        if len(frames) > 1:
            film["gif"] = os.path.join(out, name + ".gif").replace("\\", "/")
            first, *rest = [Image.open(p).convert("RGB") for p in frames]
            first.save(film["gif"], save_all=True, append_images=rest, duration=FRAME_MS, loop=0)
        films.append(film)
    return films
