#!/usr/bin/env python3
"""Suites EditMode + PlayMode par le pont fichier de l'éditeur Unity ouvert (contrat C8), isolement des KO, rejeu.

    python unity_tests.py --project <projectRoot> --out <dir> [--timeout 600] [--budget 2400]
                          [--baseline <file> | --no-baseline]

Baseline de main (défaut W:/aidp-cache/unity-baseline/PixelHood/latest.json si présent) :
{"sha","failing":[...],"flaky":[...],"totals":{}}. Un échec dont le nom y figure est `known_on_base: true` : jamais
rejoué, rangé dans `known_failures`, hors ko/flaky/order_dependent/unverified et hors code de sortie. Sortie :
`baseline` {sha, path} ou null.

Chaque test en échec est rejoué seul, deux fois : échoue aux deux = `ko`, passe aux deux = `order_dependent`
(échoue seulement dans la suite), mixte = `flaky`, rejeu sans test trouvé = `unverified`. Écrit
<out>/unity-tests.json. Jamais de batchmode, l'éditeur reste ouvert. Budget dépassé : les échecs restants sont
`ko` (note « not rerun: budget »). Sortie : 0 aucun ko, 1 au moins un ko, 2 éditeur, pont ou binaire aidp
injoignable, ou erreur inattendue (champ `error` du JSON).
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import time

RERUNS = 2
DEFAULT_BASELINE = "W:/aidp-cache/unity-baseline/PixelHood/latest.json"


class Unreachable(Exception):
    pass


def classify(passes):
    """passes : un résultat par rejeu isolé (True passe, False échoue, None aucun test trouvé)
    -> 'ko' | 'order_dependent' | 'flaky' | 'unverified'."""
    if None in passes:
        return "unverified"
    if not any(passes):
        return "ko"
    return "order_dependent" if all(passes) else "flaky"


def parse_focus(stdout):
    """`aidp flow unity-focus` : seul un JSON avec `focused: true` (et éditeur trouvé) vaut focus."""
    try:
        r = json.loads(stdout)
    except ValueError:
        return False
    return isinstance(r, dict) and r.get("focused") is True and r.get("editor_found") is not False


def triage(name, rerun, expired):
    """Rejoue `name` seul RERUNS fois ; budget épuisé avant un rejeu : ko sans rejeu. -> (kind, note|None)."""
    passes = []
    for _ in range(RERUNS):
        if expired():
            return "ko", "not rerun: budget"
        passes.append(rerun(name))
    kind = classify(passes)
    return kind, "rerun matched no test" if kind == "unverified" else None


def load_baseline(path):
    """-> (noms connus sur main, {sha, path}) ; (set(), None) si le fichier manque ou est illisible."""
    try:
        with open(path, encoding="utf-8") as f:
            b = json.load(f)
        return set(b.get("failing", [])) | set(b.get("flaky", [])), {"sha": b.get("sha"), "path": path}
    except (OSError, ValueError, AttributeError, TypeError):
        return set(), None


def find_aidp():
    fallback = "D:/AIDP/bin/aidp.exe"
    exe = shutil.which("aidp") or (fallback if os.path.exists(fallback) else None)
    if not exe:
        raise Unreachable("aidp binary not found (PATH, %s)" % fallback)
    return exe


def focus():
    """PlayMode : éditeur au premier plan (`aidp flow unity-focus`), un nouvel essai, puis injoignable."""
    exe = find_aidp()
    for _ in range(2):
        try:
            p = subprocess.run([exe, "flow", "unity-focus"], capture_output=True, text=True, timeout=60)
            if p.returncode == 0 and parse_focus(p.stdout):
                return
        except (OSError, subprocess.TimeoutExpired):
            pass
    raise Unreachable("unity-focus failed")


def run(project, mode, timeout, names=None):
    """Une requête C8 ; renvoie le JSON de résultat. Pas de résultat au délai ou résultat en erreur : Unreachable."""
    if mode == "PlayMode":
        focus()
    base = os.path.join(project, ".aidp", "test-results")
    rid = "ut-%d" % time.time_ns()
    os.makedirs(os.path.join(base, "requests"), exist_ok=True)
    req = os.path.join(base, "requests", "%s-%s.json" % (rid, mode))
    with open(req + ".tmp", "w", encoding="utf-8") as f:
        json.dump({"filter": names} if names else {}, f)
    os.replace(req + ".tmp", req)
    res = os.path.join(base, "%s-%s.json" % (rid, mode))
    end = time.time() + timeout
    while time.time() < end:
        if os.path.exists(res):
            try:
                with open(res, encoding="utf-8") as f:
                    r = json.load(f)
            except (ValueError, OSError):  # écriture en cours : on réessaie jusqu'au délai
                time.sleep(1)
                continue
            if r.get("error"):
                raise Unreachable("bridge error: %s" % r["error"])
            return r
        time.sleep(3)
    raise Unreachable("no %s result in %ds" % (mode, timeout))


def passed_alone(r):
    """None : le filtre n'a trouvé aucun test (rien de prouvé)."""
    if r.get("total", 0) == 0:
        return None
    return r.get("failed", 1) == 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--project", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--timeout", type=int, default=600)
    ap.add_argument("--budget", type=int, default=2400)
    ap.add_argument("--baseline")
    ap.add_argument("--no-baseline", action="store_true")
    ap.add_argument("--filter", help="noms complets separes par ';' : ne lance que ces tests, sans triage")
    ap.add_argument("--mode", choices=("EditMode", "PlayMode"), default="PlayMode")
    ap.add_argument("--suite", action="store_true", help="avec --mode : toute la suite de ce mode, sans triage")
    a = ap.parse_args()
    t0 = time.time()
    if a.filter or a.suite:  # boucle rapide d'un fix : un seul run filtre, resultat brut sur stdout
        names = [n.strip() for n in a.filter.split(";") if n.strip()] if a.filter else None
        try:
            r = run(a.project, a.mode, a.timeout, names)
        except Unreachable as e:
            print("blocked: unity-editor (%s)" % e, file=sys.stderr)
            return 2
        r["duration_s"] = round(time.time() - t0)
        print(json.dumps(r))
        return 0 if passed_alone(r) else 1
    known, info = (set(), None) if a.no_baseline else load_baseline(a.baseline or DEFAULT_BASELINE)
    out = {"editmode": None, "playmode": None, "ko": [], "flaky": [], "order_dependent": [], "unverified": [],
           "known_failures": []}
    out["baseline"] = info
    code = 0
    try:
        def rerun(mode):
            return lambda name: passed_alone(run(a.project, mode, a.timeout, [name]))

        for mode in ("EditMode", "PlayMode"):
            r = run(a.project, mode, a.timeout)
            out[mode.lower()] = {"total": r.get("total", 0), "passed": r.get("passed", 0)}
            for f in r.get("failures", []):
                if f["name"] in known:
                    out["known_failures"].append({"name": f["name"], "mode": mode, "message": f.get("message"),
                                                  "stack": f.get("stack"), "known_on_base": True})
                    continue
                kind, note = triage(f["name"], rerun(mode), lambda: time.time() - t0 > a.budget)
                e = {"name": f["name"], "mode": mode, "message": f.get("message"), "stack": f.get("stack"), "known_on_base": False}
                if note:
                    e["note"] = note
                out[kind].append(e)
        code = 1 if out["ko"] else 0
    except Unreachable as e:
        out["error"] = str(e)
        code = 2
        print("blocked: unity-editor (%s)" % e, file=sys.stderr)
    except Exception as e:  # noqa: BLE001 - jamais un faux « ko » : JSON partiel + code 2
        out["error"] = "%s: %s" % (type(e).__name__, e)
        code = 2
        print("error: %s" % out["error"], file=sys.stderr)
    out["duration_s"] = round(time.time() - t0)
    os.makedirs(a.out, exist_ok=True)
    with open(os.path.join(a.out, "unity-tests.json"), "w", encoding="utf-8") as f:
        json.dump(out, f, indent=2)
    return code


if __name__ == "__main__":
    sys.exit(main())
