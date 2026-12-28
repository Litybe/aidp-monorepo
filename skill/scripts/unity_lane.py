#!/usr/bin/env python3
"""Verification Unity en batchmode sur un projet permanent par lane (dev, bug).

    unity_lane.py verify --lane dev|bug --source <checkout> [--ref R] [--tests none|EditMode|PlayMode|all] [--filter "A;B"] [--timeout 1800] [--film]
                         [--working-tree]
    unity_lane.py baseline --lane dev|bug [--ref origin/main]
    unity_lane.py editor-log --path <projectRoot>/Logs/Editor.log [--max 20]   # erreurs compile/shader/import en JSON plafonne

--working-tree : teste les fichiers non commites de --source (nouveaux compris) sans toucher a sa branche ni a son index.
--film (PlayMode) : filme chaque scenario joue ; `films` donne une planche de 6 images et un GIF par scenario.

Un JSON sur stdout. Code 0 ok, 1 pas ok (aucun test joue compris), 2 erreur d'infrastructure (verrou, Unity ou projet
absent, Unity arrete sans resultat, git). Echecs connus : .github/unity-known-failures.txt du commit teste, comme la CI.
Lane dev/bug : AIDP_UNITY_LANE_DEV / AIDP_UNITY_LANE_BUG. Jamais le projet de la lane test. Library et paquets ignores
restent (git clean sans -x). Logs et XML : W:/aidp-cache/unity-lane/<lane>/. Lanes : worktrees uwt du depot W:/PixelHood.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import unity_batch as ub  # noqa: E402

LANES = {"dev": ("AIDP_UNITY_LANE_DEV", "W:/wt/PixelHood/lane-dev"),
         "bug": ("AIDP_UNITY_LANE_BUG", "W:/wt/PixelHood/lane-bug")}
OUT_DIR = "W:/aidp-cache/unity-lane"
BASELINE_DIR = "W:/aidp-cache/unity-baseline/PixelHood"
KNOWN_FAILURES = ".github/unity-known-failures.txt"
NO_TEST = "no test ran: --filter matches nothing"
COMPILE_FAILED = "Scripts have compiler errors"
STACK_MAX = 2000
LOCK_WAIT = 900
FILM_ENV = "AIDP_PLAYTEST_FILM"
ERR_RE = re.compile(r"^(?P<file>[^\r\n(]+)\((?P<line>\d+),\d+\): error (?P<code>CS\d+): (?P<msg>.*)$")
MODES = {"none": [], "EditMode": ["EditMode"], "PlayMode": ["PlayMode"], "all": ["EditMode", "PlayMode"]}


class Infra(Exception):
    pass


def parse_compile_errors(text):
    seen, out = set(), []
    for l in text.splitlines():
        m = ERR_RE.match(l.strip())
        if m:
            e = {"file": m["file"], "line": int(m["line"]), "message": m["code"] + ": " + m["msg"].strip()}
            k = (e["file"], e["line"], e["message"])
            if k not in seen:
                seen.add(k)
                out.append(e)
    return out


LOG_KINDS = {"shader": re.compile(r"Shader error in "),
             "import": re.compile(r"Failed to import|Asset import failed|Error importing|ImportError", re.I)}


def summarize_editor_log(text, path, cap=ub.ERROR_LINES_MAX):
    """Editor.log -> {log, bytes, <kind>: {count, items}} ; count = total trouve, items plafonne a `cap` (jamais cache)."""
    found = {"compile": [e["file"] + "(" + str(e["line"]) + "): " + e["message"] for e in parse_compile_errors(text)]}
    for kind, rx in LOG_KINDS.items():
        seen = []
        for l in text.splitlines():
            if rx.search(l) and l.strip()[:300] not in seen:
                seen.append(l.strip()[:300])
        found[kind] = seen
    out = {"log": path.replace("\\", "/"), "bytes": len(text.encode("utf-8", "replace"))}
    for kind, items in found.items():
        out[kind] = {"count": len(items), "items": items[:cap]}
    return out


def parse_nunit(xml_text):
    """NUnit 3 -> {total, passed, failed, skipped, failures:[{name,message,stack}]}."""
    r = {"total": 0, "passed": 0, "failed": 0, "skipped": 0, "failures": []}
    for tc in ET.fromstring(xml_text).iter("test-case"):
        res = (tc.get("result") or "").lower()
        r["total"] += 1
        if res == "passed":
            r["passed"] += 1
        elif res == "failed":
            r["failed"] += 1
            msg = tc.findtext("failure/message") or tc.findtext("reason/message") or ""
            r["failures"].append({"name": tc.get("fullname") or tc.get("name"), "message": msg.strip(),
                                  "stack": (tc.findtext("failure/stack-trace") or "").strip()[:STACK_MAX]})
        else:
            r["skipped"] += 1
    return r


def build_result(lane, project, ref, sha, errors, tests, seconds, log):
    # un filtre peut ne viser qu'un des deux modes : seul un total nul sur tous les modes est une erreur
    empty = not errors and bool(tests) and not any(t["total"] for t in tests.values())
    ok = not errors and not empty and all(t["failed"] == 0 for t in tests.values())
    res = {"ok": ok, "lane": lane, "project": project, "ref": ref, "sha": sha,
           "compile": {"ok": not errors, "errors": errors}, "tests": tests, "seconds": seconds, "log": log}
    return dict(res, error=NO_TEST) if empty else res


def apply_baseline(res, known):
    """Les echecs connus du depot ne comptent pas dans `ok` : known_on_base, new_failed."""
    for t in res["tests"].values():
        for f in t.get("failures", []):
            f["known_on_base"] = f["name"] in known
        t["new_failed"] = sum(1 for f in t.get("failures", []) if not f["known_on_base"])
    res["ok"] = res["compile"]["ok"] and not res.get("error") and all(t["new_failed"] == 0 for t in res["tests"].values())
    return res


def load_known(project):
    try:
        with open(os.path.join(project, KNOWN_FAILURES), encoding="utf-8-sig") as f:
            return {l.strip() for l in f if l.strip() and not l.lstrip().startswith("#")}
    except FileNotFoundError:
        return set()


def validate_args(a):
    if a.lane not in LANES:
        raise Infra("lane inconnue: " + str(a.lane))
    if a.cmd == "verify" and (not a.source or not os.path.isdir(a.source)):
        raise Infra("--source introuvable")


def lane_project(lane):
    env, default = LANES[lane]
    p = os.path.abspath(os.environ.get(env, default))
    if not os.path.isfile(os.path.join(p, "ProjectSettings", "ProjectVersion.txt")):
        raise Infra("projet de lane introuvable: " + p)
    return p


def unity_running(project):
    lf = os.path.join(project, "Temp", "UnityLockfile")
    if not os.path.exists(lf):
        return False
    try:
        open(lf, "ab").close()
        return False
    except OSError:
        return True


def git(project, *args, env=None):
    r = subprocess.run(["git", "-C", project] + list(args), capture_output=True, text=True, env=env)
    if r.returncode:
        raise Infra("git %s: %s" % (" ".join(args[:2]), (r.stderr or r.stdout).strip()[:300]))
    return r.stdout.strip()


def snapshot(source):
    """Commit sans reference des fichiers de `source` tels quels ; copie de l'index, donc branche et index intacts."""
    with tempfile.TemporaryDirectory() as tmp:
        index = os.path.join(tmp, "index")
        shutil.copy2(os.path.join(source, git(source, "rev-parse", "--git-path", "index")), index)
        env = dict(os.environ, GIT_INDEX_FILE=index)
        git(source, "add", "-A", env=env)
        return git(source, "commit-tree", git(source, "write-tree", env=env), "-p", "HEAD", "-m", "unity_lane: working tree")


def checkout(project, source, ref):
    git(project, "fetch", "--quiet", source, ref)
    # avant le checkout : un .meta cree par le run precedent et versionne depuis le ferait refuser
    git(project, "reset", "--hard", "--quiet")
    git(project, "clean", "-fd", "--quiet")  # pas -x : Library et paquets ignores restent
    git(project, "checkout", "--quiet", "--detach", "FETCH_HEAD")
    return git(project, "rev-parse", "HEAD")


def log_tail(log_text):
    lines = [l.strip()[:200] for l in log_text.splitlines() if l.strip()]
    return " | ".join(lines[-8:]) or "aucun journal"


def run_unity(cmd, log, deadline):
    proc = ub.start_unity(cmd)
    while proc.poll() is None:
        if time.time() > deadline:
            ub.kill_tree(proc.pid)
            proc.wait()
            raise Infra("timeout Unity")
        time.sleep(ub.POLL_SECONDS)
    return open(log, encoding="utf-8", errors="replace").read() if os.path.isfile(log) else ""


def unity_pass(editor, project, out, mode, filt, deadline):
    """mode None = compilation seule. -> (erreurs de compilation, resultat NUnit ou None)."""
    tag = mode or "compile"
    log, xml = os.path.join(out, tag + ".log"), os.path.join(out, tag + ".xml")
    for old in (log, xml):  # un Unity qui n'ecrit rien ferait lire ceux du run precedent
        if os.path.isfile(old):
            os.remove(old)
    # PlayMode garde le rendu : avec -nographics les Animator ne jouent pas et les tests de scene ne finissent pas
    # le serveur du compilateur Burst occupe 1 Go et les tests s'en passent
    cmd = [editor, "-batchmode", "--burst-disable-compilation"] + ([] if mode == "PlayMode" else ["-nographics"]) + ["-projectPath", project, "-logFile", log]
    if mode:
        cmd += ["-runTests", "-testPlatform", mode, "-testResults", xml]
        if filt:
            cmd += ["-testFilter", filt]
    else:
        cmd += ["-quit"]
    text = run_unity(cmd, log, deadline)
    errors = parse_compile_errors(text)
    if not errors and COMPILE_FAILED in text:  # .asmdef en double, reference absente : aucun `error CS`
        errors = [{"file": None, "line": None, "message": log_tail(text[:text.index(COMPILE_FAILED)])}]
    if not mode or errors:
        return errors, None
    if not os.path.isfile(xml):
        raise Infra("Unity arrete sans resultat, voir %s : %s" % (log.replace("\\", "/"), log_tail(text)))
    return errors, parse_nunit(open(xml, encoding="utf-8", errors="replace").read())


def verify_locked(lane, project, source, ref, modes, filt, timeout):
    editor = os.environ.get("AIDP_UNITY_EDITOR", ub.DEFAULT_EDITOR)
    if not os.path.isfile(editor):
        raise Infra("Unity introuvable: " + editor)
    out = os.path.join(OUT_DIR, lane)
    os.makedirs(out, exist_ok=True)
    start = time.time()
    deadline = start + timeout
    if unity_running(project):
        raise Infra("Unity deja ouvert sur " + project)
    sha = checkout(project, source, ref)
    known = load_known(project)
    errors, tests = [], {}
    for mode in modes or [None]:
        errs, res = unity_pass(editor, project, out, mode, filt, deadline)
        errors += errs
        if res is not None:
            tests[mode] = res
        if errs:
            break
    res = build_result(lane, project, ref, sha, errors, tests, round(time.time() - start), out.replace("\\", "/") + "/<compile|EditMode|PlayMode>.log")
    return apply_baseline(res, known)


LOCK_WAITED = [0.0]


def with_lock(fn):
    started = time.time()
    got = ub.acquire_lock(LOCK_WAIT)
    LOCK_WAITED[0] += time.time() - started
    if not got:
        raise Infra("verrou Unity batch occupe")
    try:
        return fn()
    finally:
        ub.release_lock()


def verify(a):
    project = lane_project(a.lane)
    # sha complet : `git fetch` refuse un sha court
    ref = snapshot(a.source) if a.working_tree else git(a.source, "rev-parse", "--verify", (a.ref or "HEAD") + "^{commit}")

    def go():
        if not a.film:
            return verify_locked(a.lane, project, a.source, ref, MODES[a.tests], a.filter, a.timeout)
        import playtest_film as film  # Pillow n'est requis que pour filmer
        film.clear(project)
        os.environ[FILM_ENV] = "1"
        res = verify_locked(a.lane, project, a.source, ref, MODES[a.tests], a.filter, a.timeout)
        res["films"] = film.collect(project, os.path.join(OUT_DIR, a.lane, "film"))
        return res

    return dict(with_lock(go), working_tree=a.working_tree)


def baseline(a):
    project = lane_project(a.lane)
    ref = a.ref or "origin/main"

    def go():
        git(project, "fetch", "--quiet", "origin")
        r = verify_locked(a.lane, project, project, ref, MODES[a.tests], None, a.timeout)
        if r.get("error"):
            raise Infra(r["error"])  # une reference vide masquerait tout
        failing, flaky = [], []
        for mode, t in r["tests"].items():
            names = [f["name"] for f in t["failures"]]
            if not names:
                continue
            again = verify_locked(a.lane, project, project, r["sha"], [mode], ";".join(names), a.timeout)["tests"].get(mode, {"failures": [{"name": n} for n in names]})
            still = {f["name"] for f in again["failures"]}
            failing += [n for n in names if n in still]
            flaky += [n for n in names if n not in still]
        return {"sha": r["sha"], "failing": failing, "flaky": flaky,
                "totals": {m: {k: t[k] for k in ("total", "passed", "failed", "skipped")} for m, t in r["tests"].items()},
                "compile": r["compile"]}

    res = with_lock(go)
    os.makedirs(BASELINE_DIR, exist_ok=True)
    for n in (res["sha"] + ".json", "latest.json"):
        json.dump(res, open(os.path.join(BASELINE_DIR, n), "w"), indent=1)
    return res


def main(argv=None):
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    el = sub.add_parser("editor-log")
    el.add_argument("--path", required=True)
    el.add_argument("--max", type=int, default=ub.ERROR_LINES_MAX)
    for name in ("verify", "baseline"):
        p = sub.add_parser(name)
        p.add_argument("--lane", required=True, choices=sorted(LANES))
        commit = p.add_mutually_exclusive_group()
        commit.add_argument("--ref")
        p.add_argument("--timeout", type=int, default=ub.DEFAULT_TIMEOUT)
        p.add_argument("--tests", choices=sorted(MODES), default="EditMode")
        if name == "verify":
            p.add_argument("--source", required=True)
            p.add_argument("--filter")
            p.add_argument("--film", action="store_true")
            commit.add_argument("--working-tree", action="store_true")
    a = ap.parse_args(argv)
    if a.cmd == "editor-log":
        try:
            text = open(a.path, encoding="utf-8", errors="replace").read()
        except OSError as e:
            print(json.dumps({"ok": False, "error": str(e)}))
            return 2
        print(json.dumps(summarize_editor_log(text, a.path, a.max)))
        return 0
    started = time.time()
    try:
        validate_args(a)
        res = verify(a) if a.cmd == "verify" else baseline(a)
    except (Infra, OSError) as e:
        log_call(a, started, 2, {"error": str(e)})
        print(json.dumps({"ok": False, "error": str(e)}))
        return 2
    print(json.dumps(res))
    ok = res["ok"] if "ok" in res else res["compile"]["ok"]  # baseline : reussie des que main compile
    log_call(a, started, 0 if ok else 1, res)
    return 0 if ok else 1


def log_call(a, started, code, res):
    """Une ligne par appel dans calls.jsonl : qui, quoi, attente du verrou, duree, resultat. Jamais bloquant."""
    try:
        tests = {m: {k: t.get(k) for k in ("total", "failed", "new_failed", "error")} for m, t in (res.get("tests") or {}).items()}
        line = {"at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(started)), "cmd": a.cmd, "lane": a.lane,
                "source": getattr(a, "source", None), "tests": a.tests, "filter": getattr(a, "filter", None),
                "exit": code, "seconds": round(time.time() - started), "lock_wait_seconds": round(LOCK_WAITED[0]),
                "sha": res.get("sha"), "compile_ok": (res.get("compile") or {}).get("ok"), "results": tests, "error": res.get("error")}
        os.makedirs(OUT_DIR, exist_ok=True)
        with open(os.path.join(OUT_DIR, "calls.jsonl"), "a", encoding="utf-8") as f:
            f.write(json.dumps(line) + chr(10))
    except Exception:  # noqa: BLE001 - la mesure ne doit jamais casser une verification
        pass


if __name__ == "__main__":
    sys.exit(main())
