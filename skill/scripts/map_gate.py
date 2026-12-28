#!/usr/bin/env python3
"""Verdict map : seuls les FAIL que la branche ajoute à sa base bloquent.

    map_gate.py --base origin/main [--repo .] [--ldtk F] [--graph F] [--issue N] [--out gate.json]

Lance `validate_graph.py` et `room_metrics.py --all --graph` sur la base (merge-base) et sur la
copie de travail, plus `ldtk.py validate` sur la copie de travail. Un FAIL est `new` (bloquant),
`preexisting` (déjà sur la base) ou `expected` (annoncé par l'issue). Section de l'issue :

    ## FAIL attendus
    - `R-MONDE-06` `region R2` : fermé par #12.

Sortie : 0 aucun FAIL nouveau, 1 au moins un, 2 contrôle impossible. Stdlib seule.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

FAIL_RE = re.compile(r"^\s*FAIL\s+(\S+)\s+(.*?)\s*$")
TOTAL_RE = re.compile(r"^=> (\d+) FAIL", re.M)


class GateError(Exception):
    pass


def parse(output):
    """[(salle, code, message)] ; erreur si la sortie n'a pas le total attendu."""
    total = TOTAL_RE.search(output)
    room, found = "", []
    for line in output.splitlines():
        if line.startswith("== "):
            room = line.split()[1]
        elif m := FAIL_RE.match(line):
            found.append((room, m[1], m[2]))
    if not total or int(total[1]) != len(found):
        raise GateError(f"sortie de validateur illisible :\n{output[-2000:]}")
    return found


def key(finding):
    """Identité d'un FAIL : ni une ouverture seulement déplacée ni une région agrandie ne le rendent nouveau."""
    room, code, msg = finding
    msg = re.sub(r" \(\d+ salles\)", "", msg)
    return room, code, re.sub(r"(ouverture en) \d+", r"\1 #", msg)


def expected_from(body):
    """[(code, cible)] de la section « FAIL attendus » de l'issue."""
    section = re.search(r"^## FAIL attendus[ \t\r]*\n(.*?)(?=^## |\Z)", body, re.M | re.S)
    expected = []
    for line in (section[1] if section else "").splitlines():
        if line.lstrip().startswith(("-", "*", "|")) and not re.match(r"\s*\|[\s|:-]*(Code\b|$)", line):
            tokens = re.findall(r"`([^`]+)`", line)
            if len(tokens) < 2:
                raise GateError(f"FAIL attendu illisible (code et cible entre accents graves) : {line.strip()}")
            expected.append((tokens[0], tokens[1]))
    return expected


def classify(base, head, expected):
    known = Counter(map(key, base))
    result = {"new": [], "expected": [], "preexisting": []}
    for finding in head:
        room, code, msg = finding
        text = " ".join(p for p in (room, code, msg) if p)
        if known[key(finding)] > 0:
            known[key(finding)] -= 1
            result["preexisting"].append(text)
        elif any(code == c and re.search(rf"(?<!\w){re.escape(target)}(?!\w)", f"{room} {msg}")
                 for c, target in expected):
            result["expected"].append(text)
        else:
            result["new"].append(text)
    return result


def run(cmd, cwd):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, encoding="utf-8",
                          errors="replace", env={**os.environ, "PYTHONUTF8": "1"})


def checked(cmd, cwd):
    done = run(cmd, cwd)
    if done.returncode:
        raise GateError(f"{' '.join(cmd)} : {done.stderr.strip() or done.stdout.strip()}")
    return done.stdout


def validate(skills, ldtk, graph):
    found = []
    if graph.is_file():
        script = skills / "map-world-design/scripts/validate_graph.py"
        found += parse(run([sys.executable, str(script), str(graph), "--ldtk", str(ldtk)], None).stdout)
    script = skills / "map-room-design/scripts/room_metrics.py"
    cmd = [sys.executable, str(script), "--file", str(ldtk), "--all"]
    if graph.is_file():
        cmd += ["--graph", str(graph)]
    return found + parse(run(cmd, None).stdout)


def gate(a):
    repo, skills = Path(a.repo).resolve(), Path(a.skills)
    ldtk = repo / a.ldtk
    if not ldtk.is_file():
        raise GateError(f"{ldtk} introuvable")
    fork = checked(["git", "merge-base", a.base, "HEAD"], repo).strip()
    expected = expected_from(checked(["gh", "issue", "view", a.issue, "--json", "body", "-q", ".body"], repo)) \
        if a.issue else []
    with tempfile.TemporaryDirectory() as tmp:
        old = [Path(tmp) / "base.ldtk", Path(tmp) / "base_graph.json"]
        for target, rel in zip(old, (a.ldtk, a.graph)):
            rel = rel.replace("\\", "/")
            if checked(["git", "ls-tree", "--name-only", fork, "--", rel], repo).strip():
                target.write_bytes(subprocess.run(["git", "show", f"{fork}:{rel}"], cwd=repo,
                                                  capture_output=True, check=True).stdout)
        base = validate(skills, *old) if old[0].is_file() else []
    result = classify(base, validate(skills, ldtk, repo / a.graph), expected)
    valid = run([sys.executable, str(skills / "ldtk/scripts/ldtk.py"), "--file", str(ldtk), "validate"], None)
    if "Traceback" in valid.stderr:
        raise GateError(f"ldtk validate n'a pas tourné :\n{valid.stderr[-2000:]}")
    if valid.returncode:
        result["new"].append(f"ldtk validate : {(valid.stdout + valid.stderr).strip()[-1000:]}")
    return {"ok": not result["new"], "base": fork, **result}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--base", required=True, help="branche visée par la PR, ex. origin/main")
    ap.add_argument("--repo", default=".")
    ap.add_argument("--ldtk", default="Assets/MAP_LDTK/Map1.ldtk")
    ap.add_argument("--graph", default="Docs/MapDesign/world_graph.json")
    ap.add_argument("--issue", help="issue GitHub dont la section « FAIL attendus » exempte")
    ap.add_argument("--skills", default=str(Path.home() / ".claude/skills"))
    ap.add_argument("--out")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    try:
        result = gate(a)
        if a.out:
            Path(a.out).parent.mkdir(parents=True, exist_ok=True)
            Path(a.out).write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    except (GateError, OSError, subprocess.CalledProcessError) as error:
        result = {"ok": False, "error": str(error)}
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 2 if "error" in result else 0 if result["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
