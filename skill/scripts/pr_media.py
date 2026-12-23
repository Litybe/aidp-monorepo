"""Depose des GIF ou des planches sur la branche `playtest-media` du depot et affiche les lignes Markdown pour la PR.

Usage : pr_media.py --repo <proprietaire/depot> --pr <n> <fichier> [<fichier> ...]
La branche ne porte que des medias : aucune PR ne la merge. Un fichier de meme nom est remplace.
"""
import argparse
import base64
import json
import os
import subprocess
import sys

BRANCH = "playtest-media"


def gh(path, method="GET", body=None):
    """Reponse JSON de l'API GitHub, ou None sur un 404."""
    args = ["gh", "api", path, "--method", method] + (["--input", "-"] if body is not None else [])
    r = subprocess.run(args, input=json.dumps(body) if body is not None else None, capture_output=True, text=True, encoding="utf-8")
    if r.returncode == 0:
        return json.loads(r.stdout)
    if "HTTP 404" in r.stderr:
        return None
    raise RuntimeError("gh api %s %s: %s" % (method, path, r.stderr.strip()))


def ensure_branch(repo):
    if gh("repos/%s/git/ref/heads/%s" % (repo, BRANCH)):
        return
    entry = {"path": "README.md", "mode": "100644", "type": "blob", "content": "GIF et planches des PR. Branche jamais mergee.\n"}
    tree = gh("repos/%s/git/trees" % repo, "POST", {"tree": [entry]})
    commit = gh("repos/%s/git/commits" % repo, "POST", {"message": "chore: medias des PR", "tree": tree["sha"], "parents": []})
    gh("repos/%s/git/refs" % repo, "POST", {"ref": "refs/heads/" + BRANCH, "sha": commit["sha"]})


def upload(repo, pr, path):
    name = os.path.basename(path)
    target = "pr-%d/%s" % (pr, name)
    url = "repos/%s/contents/%s" % (repo, target)
    with open(path, "rb") as handle:
        body = {"message": "media: " + target, "branch": BRANCH, "content": base64.b64encode(handle.read()).decode()}
    existing = gh(url + "?ref=" + BRANCH)
    if existing:
        body["sha"] = existing["sha"]
    gh(url, "PUT", body)
    return "![%s](https://github.com/%s/blob/%s/%s?raw=true)" % (os.path.splitext(name)[0], repo, BRANCH, target)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--repo", required=True)
    p.add_argument("--pr", type=int, required=True)
    p.add_argument("files", nargs="+")
    a = p.parse_args()
    missing = [f for f in a.files if not os.path.isfile(f)]
    if missing:
        sys.exit("introuvable : " + ", ".join(missing))
    ensure_branch(a.repo)
    for f in a.files:
        print(upload(a.repo, a.pr, f))


if __name__ == "__main__":
    main()
