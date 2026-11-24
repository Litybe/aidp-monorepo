#!/usr/bin/env python3
r"""Minimal client for the Pixellab REST API v2 (Pro endpoints missing from the MCP).

The token is read from the `pixellab` MCP server entry in ~/.claude.json (the one
rotate_secret.py maintains) or from $PIXELLAB_TOKEN. It is never printed.

Usage:
  pixellab_api.py post <endpoint> <body.json> [--out DIR] [--no-wait] [--timeout S]
  pixellab_api.py job <job_id> [--out DIR] [--timeout S]
  pixellab_api.py cancel <job_id>
  pixellab_api.py get <path>                  e.g. get balance
  pixellab_api.py upload <image>              -> prints upload:<id>

Placeholders in body.json (paths relative to the JSON file):
  "@img:x.png"   -> {"type":"base64","base64":...,"format":"png"}
  "@frame:x.png" -> {"image": <@img>, "size": {"width":w,"height":h}}
  "@size:x.png"  -> {"width":w,"height":h}
  "@palette:rosy-42" -> {"colors":[...],"name":"Rosy 42"} (assets/<name>.json or a path)
Every base64 image found in the job result is saved as frame_NNN.png in --out,
plus result.json (base64 stripped).
"""
import argparse, base64, json, os, re, struct, sys, time, uuid
import urllib.request, urllib.error

BASE = "https://api.pixellab.ai/v2"
CLAUDE_JSON = os.path.expanduser("~/.claude.json")
TOKEN_RE = re.compile(r"pixl_[A-Za-z0-9]+")


def token():
    t = os.environ.get("PIXELLAB_TOKEN")
    if t:
        return t
    try:
        with open(CLAUDE_JSON, encoding="utf-8") as f:
            cfg = json.load(f)
    except OSError:
        sys.exit("~/.claude.json not found and PIXELLAB_TOKEN not set")
    servers = [cfg.get("mcpServers", {}).get("pixellab")]
    servers += [p.get("mcpServers", {}).get("pixellab") for p in cfg.get("projects", {}).values()]
    for s in servers:
        if s:
            m = TOKEN_RE.search(json.dumps(s))
            if m:
                return m.group(0)
    sys.exit("no pixellab token found in ~/.claude.json")


def request(method, path, body=None, raw=None, ctype="application/json"):
    url = path if path.startswith("http") else f"{BASE}/{path.lstrip('/')}"
    data = raw if raw is not None else (json.dumps(body).encode() if body is not None else None)
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("Authorization", f"Bearer {token()}")
    req.add_header("User-Agent", "pixellab-skill/1.0")
    if data is not None:
        req.add_header("Content-Type", ctype)
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            txt = r.read().decode("utf-8")
            return json.loads(txt) if txt else {}
    except urllib.error.HTTPError as e:
        detail = e.read().decode("utf-8", "replace")[:2000]
        sys.exit(f"HTTP {e.code} on {method} {path}: {detail}")


def png_size(path):
    with open(path, "rb") as f:
        head = f.read(24)
    if head[:8] == b"\x89PNG\r\n\x1a\n":
        return struct.unpack(">II", head[16:24])
    try:
        from PIL import Image
        with Image.open(path) as im:
            return im.size
    except Exception:
        sys.exit(f"cannot read image size of {path}")


def b64img(path):
    with open(path, "rb") as f:
        data = base64.b64encode(f.read()).decode()
    fmt = "jpeg" if path.lower().endswith((".jpg", ".jpeg")) else "png"
    return {"type": "base64", "base64": data, "format": fmt}


def expand(node, root):
    if isinstance(node, dict):
        return {k: expand(v, root) for k, v in node.items()}
    if isinstance(node, list):
        return [expand(v, root) for v in node]
    if isinstance(node, str) and node.startswith("@"):
        kind, _, rel = node[1:].partition(":")
        if kind == "palette" and rel:
            p = rel if os.path.isabs(rel) else os.path.join(root, rel)
            if not os.path.exists(p):  # bare name -> skill assets
                p = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", rel + ".json")
            with open(p, encoding="utf-8") as f:
                pal = json.load(f)
            return {"colors": pal["colors"], "name": pal.get("name")}
        if kind in ("img", "frame", "size") and rel:
            p = rel if os.path.isabs(rel) else os.path.join(root, rel)
            w, h = png_size(p)
            if kind == "img":
                return b64img(p)
            if kind == "size":
                return {"width": w, "height": h}
            return {"image": b64img(p), "size": {"width": w, "height": h}}
    return node


def save_images(node, out, found):
    if isinstance(node, dict):
        b = node.get("base64")
        if isinstance(b, str) and len(b) > 64:
            b = b.split(",", 1)[1] if b.startswith("data:") else b
            p = os.path.join(out, f"frame_{len(found):03d}.png")
            with open(p, "wb") as f:
                f.write(base64.b64decode(b))
            found.append(p)
            return {k: ("<saved:%s>" % os.path.basename(p) if k == "base64" else v) for k, v in node.items()}
        return {k: save_images(v, out, found) for k, v in node.items()}
    if isinstance(node, list):
        return [save_images(v, out, found) for v in node]
    return node


def wait_job(job_id, out, timeout):
    t0, delay = time.time(), 3
    while True:
        r = request("GET", f"background-jobs/{job_id}")
        st = r.get("status")
        if st in ("completed", "failed"):
            break
        lr = r.get("last_response") or {}
        if time.time() - t0 > timeout:
            print(json.dumps({"job_id": job_id, "status": st, "note": "timeout, job still running; resume with `job`"}))
            return 2
        q = lr.get("queue_position")
        print(f"[{int(time.time() - t0)}s] {st}" + (f" queue={q}" if q is not None else ""), file=sys.stderr)
        time.sleep(delay)
        delay = min(delay + 2, 10)
    os.makedirs(out, exist_ok=True)
    found = []
    clean = save_images(r, out, found)
    with open(os.path.join(out, "result.json"), "w", encoding="utf-8") as f:
        json.dump(clean, f, indent=2, ensure_ascii=False)
    print(json.dumps({"job_id": job_id, "status": r.get("status"), "usage": r.get("usage"),
                      "images": found, "result": os.path.join(out, "result.json")}, indent=2))
    return 0 if r.get("status") == "completed" else 1


def upload(path):
    boundary = uuid.uuid4().hex
    with open(path, "rb") as f:
        data = f.read()
    name = os.path.basename(path)
    body = (f"--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n"
            f"Content-Type: application/octet-stream\r\n\r\n").encode() + data + f"\r\n--{boundary}--\r\n".encode()
    r = request("POST", "uploads", raw=body, ctype=f"multipart/form-data; boundary={boundary}")
    print(json.dumps(r, indent=2))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("post"); p.add_argument("endpoint"); p.add_argument("body")
    p.add_argument("--out", default="pixellab_out"); p.add_argument("--no-wait", action="store_true")
    p.add_argument("--timeout", type=int, default=900)
    j = sub.add_parser("job"); j.add_argument("job_id"); j.add_argument("--out", default="pixellab_out")
    j.add_argument("--timeout", type=int, default=900)
    c = sub.add_parser("cancel"); c.add_argument("job_id")
    g = sub.add_parser("get"); g.add_argument("path")
    u = sub.add_parser("upload"); u.add_argument("image")
    a = ap.parse_args()

    if a.cmd == "post":
        with open(a.body, encoding="utf-8-sig") as f:
            body = expand(json.load(f), os.path.dirname(os.path.abspath(a.body)))
        r = request("POST", a.endpoint, body)
        jid = r.get("background_job_id")
        if not jid:  # synchronous endpoint
            os.makedirs(a.out, exist_ok=True)
            found = []
            clean = save_images(r, a.out, found)
            with open(os.path.join(a.out, "result.json"), "w", encoding="utf-8") as f:
                json.dump(clean, f, indent=2, ensure_ascii=False)
            print(json.dumps({"images": found, "usage": r.get("usage"), "result": os.path.join(a.out, "result.json")}, indent=2))
            return 0
        print(json.dumps({"background_job_id": jid, "usage": r.get("usage")}), file=sys.stderr)
        if a.no_wait:
            print(json.dumps({"background_job_id": jid}))
            return 0
        return wait_job(jid, a.out, a.timeout)
    if a.cmd == "job":
        return wait_job(a.job_id, a.out, a.timeout)
    if a.cmd == "cancel":
        print(json.dumps(request("DELETE", f"background-jobs/{a.job_id}"), indent=2))
    elif a.cmd == "get":
        print(json.dumps(request("GET", a.path), indent=2))
    elif a.cmd == "upload":
        upload(a.image)
    return 0


if __name__ == "__main__":
    sys.exit(main())
