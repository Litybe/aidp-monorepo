#!/usr/bin/env python3
"""Lance Unity en mode batch sur un worktree jetable pour creer ou modifier prefabs, scenes et .meta (jamais a la main).

Usage : unity_batch.py --project <worktree> --method <Classe.Methode> [--arg nom=valeur ...] [--log chemin]
                       [--timeout 1800] [--editor Unity.exe] [--no-seed] [--keep-lock-wait 900]
Sortie : JSON {ok, exit, seconds, log, errors, changed, bad_meta}. Code 0 si Unity sort a 0, sans erreur de compilation,
sans ligne "[CLI] FAIL" et sans .meta invalide ; 1 sinon ; 2 sur erreur d'usage ; 3 si le projet est un projet vivant.

Points d'entree du projet PixelHood (Assets/Scripts/Editor/Cli/) :
  Game.Cli.Editor.CliCommands.BuildScene   --arg builderType=Game.Playtest.EditorTools.PlaytestArenaBuilder [--arg builderMethod=Build]
  Game.Cli.Editor.CliCommands.CreatePrefab --arg recipe=<recette.json>
  Game.Cli.Editor.CliCommands.EditScene    --arg recipe=<recette.json>
  Game.Cli.Editor.CliCommands.Reimport     [--arg paths=Assets/A;Assets/B]   (genere aussi les .meta manquants)

Regles :
- Refuse tout projet sous un dossier vivant (AIDP_UNITY_LIVE, defaut W:/PixelHood) : l'editeur ouvert
  n'est jamais touche.
- Un seul Unity batch a la fois (verrou W:/aidp-cache/unity-batch.lock, attente bornee), pour la memoire et le CPU.
- Les paquets integres gitignores (Packages/com.*, ex. Animancer) sont copies depuis AIDP_UNITY_EMBEDDED
  (defaut W:/PixelHood/Packages) quand ils manquent : sans eux rien ne compile dans un worktree.
- Library absente : clonee en copy-on-write depuis le golden uwt (`uwt hydrate`, Dev Drive ReFS, meme volume que le
  depot), sinon copiee depuis le cache W:/aidp-cache/unity-library-seed (rempli par la premiere execution reussie).
- Seul le processus lance ici est tue (par PID) en cas de depassement de delai. La ligne de commande Unity n'est jamais affichee.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import time

DEFAULT_EDITOR = "C:/Unity_Install/6000.6.8f1/Editor/Unity.exe"
DEFAULT_LIVE = "W:/PixelHood"
DEFAULT_EMBEDDED = "W:/PixelHood/Packages"
SEED_DIR = "W:/aidp-cache/unity-library-seed"
LOCK_FILE = "W:/aidp-cache/unity-batch.lock"
# uwt (Unity-Technologies/unity-worktree-cow), skill partage ; Git Bash par son chemin complet (pas le bash de WSL).
DEFAULT_UWT = os.path.expanduser("~/.agents/skills/unity-worktree-cow/scripts/unity-worktree-cow.sh")
DEFAULT_GIT_BASH = "D:/Program Files/Git/bin/bash.exe"
UWT_TIMEOUT = 900
DEFAULT_TIMEOUT = 1800
DEFAULT_LOCK_WAIT = 900
POLL_SECONDS = 2
ERROR_LINES_MAX = 20
GUID_RE = re.compile(r"^guid: [0-9a-f]{32}$", re.M)
COMPILE_ERROR_RE = re.compile(r"error CS\d+")
CLI_FAIL = "[CLI] FAIL"
NO_WINDOW = 0x08000000 if os.name == "nt" else 0


def norm(path):
    return os.path.normcase(os.path.abspath(path)).replace("\\", "/")


def is_live(project):
    live = [p for p in os.environ.get("AIDP_UNITY_LIVE", DEFAULT_LIVE).split(";") if p]
    p = norm(project)
    return any(p == norm(x) or p.startswith(norm(x).rstrip("/") + "/") for x in live)


def pid_alive(pid):
    if os.name == "nt":
        out = subprocess.run(["tasklist", "/FI", "PID eq %d" % pid, "/NH"], capture_output=True, text=True, errors="replace").stdout
        return str(pid) in out
    try:
        os.kill(pid, 0)
        return True
    except OSError:
        return False


def acquire_lock(wait):
    os.makedirs(os.path.dirname(LOCK_FILE), exist_ok=True)
    deadline = time.time() + wait
    while True:
        try:
            fd = os.open(LOCK_FILE, os.O_CREAT | os.O_EXCL | os.O_WRONLY)
            os.write(fd, str(os.getpid()).encode())
            os.close(fd)
            return True
        except FileExistsError:
            try:
                owner = int(open(LOCK_FILE).read().strip() or 0)
            except (OSError, ValueError):
                owner = 0
            if owner and not pid_alive(owner):
                try:
                    os.remove(LOCK_FILE)
                except OSError:
                    pass
                continue
            if time.time() > deadline:
                return False
            time.sleep(POLL_SECONDS)


def release_lock():
    try:
        os.remove(LOCK_FILE)
    except OSError:
        pass


def robocopy(src, dst):
    # codes robocopy 0..7 = succes
    r = subprocess.run(["robocopy", src.replace("/", "\\"), dst.replace("/", "\\"), "/E", "/MT:16", "/NFL", "/NDL", "/NJH", "/NJS", "/NP"],
                       capture_output=True, text=True)
    return r.returncode < 8


def prepare_packages(project):
    src = os.environ.get("AIDP_UNITY_EMBEDDED", DEFAULT_EMBEDDED)
    dst = os.path.join(project, "Packages")
    copied = []
    if not os.path.isdir(src):
        return copied
    os.makedirs(dst, exist_ok=True)
    for name in sorted(os.listdir(src)):
        s, d = os.path.join(src, name), os.path.join(dst, name)
        if os.path.isdir(s) and not os.path.exists(d) and robocopy(s, d):
            copied.append(name)
    return copied


def uwt_hydrate(project):
    """Library du golden uwt en copy-on-write. Faux si uwt, Git Bash ou le golden manquent, ou volume different."""
    uwt = os.environ.get("AIDP_UWT", DEFAULT_UWT)
    bash = os.environ.get("AIDP_GIT_BASH", DEFAULT_GIT_BASH)
    if not (os.path.isfile(uwt) and os.path.isfile(bash)):
        return False
    real = norm(os.path.realpath(project))  # chemin reel : uwt compare les volumes
    try:
        r = subprocess.run([bash, uwt, "hydrate", real, "--json"], cwd=real, capture_output=True, text=True,
                           timeout=UWT_TIMEOUT, creationflags=NO_WINDOW)
    except (OSError, subprocess.TimeoutExpired):
        return False
    return r.returncode == 0 and os.path.isdir(os.path.join(project, "Library"))


def seed_library(project):
    """'uwt', 'copy' ou '' selon la facon dont Library a ete remplie."""
    lib = os.path.join(project, "Library")
    if os.path.isdir(lib):
        return ""
    if uwt_hydrate(project):
        return "uwt"
    if os.path.isdir(SEED_DIR) and robocopy(SEED_DIR, lib):
        return "copy"
    return ""


def start_unity(cmd):
    """Lance Unity sans fenetre visible : il ouvre sa propre console, que CREATE_NO_WINDOW ne masque pas."""
    startup = None
    if os.name == "nt":
        startup = subprocess.STARTUPINFO(dwFlags=subprocess.STARTF_USESHOWWINDOW, wShowWindow=subprocess.SW_HIDE)
    return subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, startupinfo=startup)


def kill_tree(pid):
    subprocess.run(["taskkill", "/T", "/F", "/PID", str(pid)], capture_output=True)


def git_changed(project):
    r = subprocess.run(["git", "-C", project, "status", "--porcelain", "-uall", "--", "Assets"], capture_output=True, text=True)
    return [line[3:].strip().strip('"') for line in r.stdout.splitlines() if line.strip()]


def check_meta(project, changed):
    bad = []
    for rel in changed:
        if rel.endswith("/") or not rel.endswith(".meta"):
            continue
        full = os.path.join(project, rel)
        if os.path.isfile(full) and not GUID_RE.search(open(full, encoding="utf-8", errors="replace").read()):
            bad.append(rel)
    return bad


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--project", required=True)
    ap.add_argument("--method", required=True)
    ap.add_argument("--arg", action="append", default=[], help="nom=valeur, transmis a Unity sous -nom valeur")
    ap.add_argument("--log")
    ap.add_argument("--timeout", type=int, default=DEFAULT_TIMEOUT)
    ap.add_argument("--editor", default=os.environ.get("AIDP_UNITY_EDITOR", DEFAULT_EDITOR))
    ap.add_argument("--no-seed", action="store_true")
    ap.add_argument("--keep-lock-wait", type=int, default=DEFAULT_LOCK_WAIT)
    a = ap.parse_args()

    project = os.path.abspath(a.project)
    if is_live(project):
        print(json.dumps({"ok": False, "error": "projet vivant refuse: " + project}))
        return 3
    if not os.path.isfile(os.path.join(project, "ProjectSettings", "ProjectVersion.txt")) or not os.path.isfile(a.editor):
        print(json.dumps({"ok": False, "error": "projet Unity ou editeur introuvable"}))
        return 2
    log = os.path.abspath(a.log or os.path.join(project, "..", os.path.basename(project) + ".unity-batch.log"))

    cmd = [a.editor, "-batchmode", "--burst-disable-compilation", "-nographics", "-quit", "-projectPath", project, "-executeMethod", a.method, "-logFile", log]
    for item in a.arg:
        name, _, value = item.partition("=")
        cmd += ["-" + name, value]

    if not acquire_lock(a.keep_lock_wait):
        print(json.dumps({"ok": False, "error": "verrou Unity batch occupe"}))
        return 1
    start = time.time()
    code, timed_out, seeded = -1, False, ""
    try:
        packages = prepare_packages(project)
        seeded = "" if a.no_seed else seed_library(project)
        prep = round(time.time() - start)
        run_start = time.time()
        proc = start_unity(cmd)
        while proc.poll() is None:
            if time.time() - start > a.timeout:
                timed_out = True
                kill_tree(proc.pid)
                break
            time.sleep(POLL_SECONDS)
        code = proc.wait()
        unity_seconds = round(time.time() - run_start)
        text = open(log, encoding="utf-8", errors="replace").read() if os.path.isfile(log) else ""
        errors = [l.strip() for l in text.splitlines() if COMPILE_ERROR_RE.search(l) or CLI_FAIL in l][:ERROR_LINES_MAX]
        changed = git_changed(project)
        bad = check_meta(project, changed)
        ok = code == 0 and not errors and not bad and not timed_out
        if ok and not a.no_seed and not os.path.isdir(SEED_DIR):
            robocopy(os.path.join(project, "Library"), SEED_DIR)
        print(json.dumps({"ok": ok, "exit": code, "timeout": timed_out, "seconds": round(time.time() - start), "prep_seconds": prep, "unity_seconds": unity_seconds,
                          "library_seeded": seeded, "packages_copied": packages, "log": log, "errors": errors,
                          "changed": changed, "bad_meta": bad}, ensure_ascii=False))
        return 0 if ok else 1
    finally:
        release_lock()


if __name__ == "__main__":
    sys.exit(main())
