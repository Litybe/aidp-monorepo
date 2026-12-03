#!/usr/bin/env python3
"""Recupere le resultat du job GHA `Tests Unity` d'une PR et l'ecrit au format de unity_tests.py.

  python gha_unity_results.py --repo OWNER/NAME --pr N --out DIR [--check "Tests Unity"] [--wait 1200] [--poll 30]
                              [--absent-grace 180] [--queued-grace 300]

Ecrit <out>/unity-tests.json (meme forme que unity_tests.py, plus `source: "gha"` et `run_url`).
Codes : 0 resultats ecrits ; 3 indisponible (pas de check, timeout, artefact absent, infra_error,
schema != 1) : l'appelant retombe sur unity_tests.py en local. Uniquement le CLI `gh`.
"""
import argparse
import glob
import json
import os
import re
import subprocess
import sys
import tempfile
import time

ARTIFACT = "unity-tests"
MODES = ("EditMode", "PlayMode")


class Unavailable(Exception):
    pass


def gh(*args):
    p = subprocess.run(("gh",) + args, capture_output=True, text=True, timeout=300)
    if p.returncode != 0:
        raise Unavailable("gh %s: %s" % (" ".join(args[:2]), p.stderr.strip()[:200]))
    return p.stdout


def pick_check_run(check_runs, name):
    """Dernier check run (par started_at) nomme `name`, ou None."""
    runs = [c for c in check_runs if c.get("name") == name]
    return max(runs, key=lambda c: c.get("started_at") or "") if runs else None


def run_id_from_check(check):
    m = re.search(r"/actions/runs/(\d+)", check.get("details_url") or "")
    return m.group(1) if m else None


def merge_results(results):
    """results : {mode: json GHA}. Leve Unavailable si schema != 1 ou infra_error."""
    out = {"editmode": None, "playmode": None, "ko": [], "flaky": [], "order_dependent": [], "unverified": [],
           "known_failures": []}
    seconds = 0.0
    for mode in MODES:
        r = results.get(mode)
        if not isinstance(r, dict) or r.get("schema") != 1:
            raise Unavailable("%s: schema != 1 ou fichier absent" % mode)
        if r.get("infra_error"):
            raise Unavailable("%s infra_error: %s" % (mode, r["infra_error"]))
        out[mode.lower()] = {"total": r.get("total", 0), "passed": r.get("passed", 0),
                             "skipped": r.get("skipped", 0)}
        for key, known in (("ko", False), ("flaky", False), ("known_failures", True)):
            for n in r.get(key) or []:
                out[key].append({"name": n, "mode": mode, "message": None, "stack": None, "known_on_base": known})
        seconds += float(r.get("seconds") or 0)
    out["baseline"] = None
    out["duration_s"] = round(seconds)
    return out


def wait_check(repo, sha, name, wait, poll, absent_grace=180, queued_grace=300):
    """Check run termine, ou Unavailable. Attend `wait` s au plus un check qui tourne ; abandonne plus tot un check
    encore absent apres `absent_grace` s (pas de job pour ce commit) ou encore en file apres `queued_grace` s
    (runner auto-heberge eteint)."""
    t0 = time.time()
    while True:
        data = json.loads(gh("api", "repos/%s/commits/%s/check-runs?per_page=100" % (repo, sha)))
        c = pick_check_run(data.get("check_runs", []), name)
        if c and c.get("status") == "completed":
            return c
        elapsed = time.time() - t0
        if not c and elapsed >= min(absent_grace, wait):
            raise Unavailable("check %r absent apres %ds" % (name, elapsed))
        if c and c.get("status") == "queued" and elapsed >= min(queued_grace, wait):
            raise Unavailable("check %r toujours en file apres %ds (runner hors ligne ?)" % (name, elapsed))
        if elapsed >= wait:
            raise Unavailable("check %r non termine apres %ds" % (name, wait))
        time.sleep(poll)


def fetch(repo, pr, out, check, wait, poll, absent_grace=180, queued_grace=300):
    sha = gh("pr", "view", str(pr), "--repo", repo, "--json", "headRefOid", "--jq", ".headRefOid").strip()
    c = wait_check(repo, sha, check, wait, poll, absent_grace, queued_grace)
    run_id = run_id_from_check(c)
    if not run_id:
        raise Unavailable("run id introuvable (details_url)")
    results = {}
    with tempfile.TemporaryDirectory() as tmp:
        gh("run", "download", run_id, "--repo", repo, "-n", ARTIFACT, "-D", tmp)
        for mode in MODES:
            hits = glob.glob(os.path.join(tmp, "**", "unity-tests-%s.json" % mode), recursive=True)
            if not hits:
                raise Unavailable("artefact sans unity-tests-%s.json" % mode)
            with open(hits[0], encoding="utf-8") as f:
                results[mode] = json.load(f)
    merged = merge_results(results)
    merged["source"] = "gha"
    merged["run_url"] = "https://github.com/%s/actions/runs/%s" % (repo, run_id)
    merged["sha"] = sha
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "unity-tests.json"), "w", encoding="utf-8") as f:
        json.dump(merged, f, indent=2)
    return merged


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--pr", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--check", default="Tests Unity")
    ap.add_argument("--wait", type=int, default=1200)
    ap.add_argument("--poll", type=int, default=30)
    ap.add_argument("--absent-grace", type=int, default=180)
    ap.add_argument("--queued-grace", type=int, default=300)
    a = ap.parse_args(argv)
    try:
        fetch(a.repo, a.pr, a.out, a.check, a.wait, a.poll, a.absent_grace, a.queued_grace)
    except (Unavailable, ValueError, OSError, subprocess.SubprocessError) as e:
        print("gha unavailable: %s" % e, file=sys.stderr)
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())
