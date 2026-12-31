#!/usr/bin/env python3
"""Self-improvement Hermes en fin de flow AIDP.

Lancé par l'automation AIDP `hermes-learn-on-flow-end` (trigger `flow.ended`, action `command`),
ou à la main pour rattraper un ticket :

    python aidp_flow_learn.py --key GH-821 [--flow game-code] [--status done] [--dry-run]

Le gateway passe `AIDP_AUTOMATION_CONTEXT` = {"event": ..., "payload": {key, flow, status, ...}}.
Le script indexe les artefacts du flow dans le Vault (D:/AIDP/Vault/Pipelines/<projet>/<KEY>/<run>/<stage>/)
et lance UNE session Hermes oneshot (profil aidp-ro : lecture seule sur le dépôt, skills partagées
via la jonction profiles/*/skills -> hermes/skills) qui transforme les leçons réutilisables en
patchs de skills via `skill_manage`. Rapport écrit dans D:/AIDP/Vault/Reports/hermes-learn/.

Stdlib seulement. Un verrou évite deux apprentissages simultanés (écritures concurrentes de skills).
"""
from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

def _resolve_vault() -> Path:
    """`AIDP_VAULT` peut valoir `off` (shell) : seule une valeur qui est un dossier compte, puis
    la clé `vault` de ~/.aidp/config.json, puis D:/AIDP/Vault."""
    candidates = [os.environ.get("AIDP_VAULT", "")]
    try:
        cfg = json.loads((Path.home() / ".aidp" / "config.json").read_text(encoding="utf-8"))
        candidates.append(cfg.get("vault", ""))
    except (OSError, json.JSONDecodeError):
        pass
    for c in candidates:
        if c and Path(c).is_dir():
            return Path(c)
    return Path("D:/AIDP/Vault")


VAULT = _resolve_vault()
PIPELINES = VAULT / "Pipelines"
REPORT_DIR = VAULT / "Reports" / "hermes-learn"
LOCK = Path(os.environ.get("LOCALAPPDATA", "C:/Users/Litybe/AppData/Local")) / "hermes" / "cache" / "aidp_flow_learn.lock"
LEDGER = REPORT_DIR / "_ledger.jsonl"

PROFILE = os.environ.get("AIDP_LEARN_PROFILE", "aidp-ro")
# Chaîne provider:modèle essayée dans l'ordre ; on passe au suivant si le run échoue ou ne rend pas
# la ligne JSON finale. Défaut : FreeLLM, puis le modèle gratuit Hermes (Nous), puis Sonnet.
ROUTES = [r.split(":", 1) for r in os.environ.get(
    "AIDP_LEARN_ROUTES",
    "freellm:auto:smart,nous:upstage/solar-mini-4-5:free,anthropic:claude-sonnet-5-6").split(",") if ":" in r]
REASONING = os.environ.get("AIDP_LEARN_REASONING", "medium")
# `no_mcp` : sans lui, une liste de toolsets reçoit en plus tous les serveurs MCP de config.yaml.
TOOLSETS = "terminal,file,skills,code_execution,no_mcp"
MAX_TURNS = os.environ.get("AIDP_LEARN_MAX_TURNS", "40")
RUN_BUDGET = os.environ.get("AIDP_LEARN_RUN_BUDGET", "1200")  # secondes
SKIP_STATUSES = {"aborted", "cancelled"}
SKIP_FLOWS = {f for f in os.environ.get("AIDP_LEARN_SKIP_FLOWS", "flow-doctor").split(",") if f}
LOCK_WAIT_S = 1500
INTERESTING = (
    "findings.json", "verdict.md", "verdict.json", "result.json", "report.md", "diagnosis.json",
    "merge-review.md", "playtest.json", "reply.md", "plan.md", "plan.json", "review.md",
)
MAX_FILES = 120


def log(msg: str) -> None:
    print(f"[aidp_flow_learn] {msg}", flush=True)


def read_context(args: argparse.Namespace) -> dict:
    payload: dict = {}
    raw = os.environ.get("AIDP_AUTOMATION_CONTEXT", "")
    if raw:
        try:
            ctx = json.loads(raw)
            payload = ctx.get("payload") or (ctx.get("event") or {}).get("data") or {}
        except json.JSONDecodeError:
            log("AIDP_AUTOMATION_CONTEXT illisible (tronqué ?), on continue avec les arguments")
    for field in ("key", "flow", "status"):
        value = getattr(args, field)
        if value:
            payload[field] = value
    return payload


def ticket_dirs(key: str) -> list[Path]:
    if not PIPELINES.is_dir():
        return []
    return [p / key for p in PIPELINES.iterdir() if p.is_dir() and (p / key).is_dir()]


def pipeline_name(run_dir: Path) -> str:
    eff = run_dir / "effective-pipeline.yaml"
    try:
        for line in eff.read_text(encoding="utf-8", errors="replace").splitlines()[:40]:
            if line.startswith(("id:", "name:")):
                return line.split(":", 1)[1].strip().strip("'\"")
    except OSError:
        pass
    return "?"


def index_artifacts(key: str) -> str:
    lines: list[str] = []
    count = 0
    for tdir in ticket_dirs(key):
        lines.append(f"- Ticket dir : `{tdir.as_posix()}`")
        runs = sorted((r for r in tdir.iterdir() if r.is_dir() and r.name not in {"flow", "doctor"}), key=lambda r: r.name)
        for run in runs:
            stages = sorted(s.name for s in run.iterdir() if s.is_dir())
            lines.append(f"  - run `{run.name}` pipeline=`{pipeline_name(run)}` stages={stages}")
            for f in sorted(run.rglob("*")):
                if count >= MAX_FILES:
                    break
                if f.is_file() and f.name in INTERESTING:
                    lines.append(f"    - `{f.as_posix()}` ({f.stat().st_size} o)")
                    count += 1
        doctor = tdir / "doctor"
        if doctor.is_dir():
            lines.append(f"  - diagnostics flow-doctor : `{doctor.as_posix()}` ({len(list(doctor.iterdir()))} entrées)")
    return "\n".join(lines) if lines else "(aucun artefact trouvé dans le Vault)"


def build_prompt(payload: dict, index: str, report_path: Path) -> str:
    key, flow, status = payload.get("key"), payload.get("flow"), payload.get("status")
    return f"""# Rétrospective d'apprentissage — flow AIDP terminé

Ticket `{key}`, flow `{flow}`, statut final `{status}` (étape finale : `{payload.get('current') or payload.get('step')}`, détail : {payload.get('detail')!r}).

Tu es lancé APRÈS la fin du flow, hors pipeline. Tu ne dois RIEN modifier dans les dépôts (W:/PixelHood, W:/wt, D:/AIDP/src) ni dans AIDP (tickets, flows, mémoire). Ton seul effet autorisé : améliorer les skills Hermes partagées avec `skill_manage`, et écrire ton rapport.

## Artefacts du flow (Vault)
{index}

## Méthode
1. Lis d'abord les artefacts de verdict/revue/diagnostic (findings.json, verdict, report, diagnosis, result.json), puis les reply.md utiles. Ne lis pas tout : vise ce qui explique des allers-retours (need-fix, tests rouges, escalade, échecs, corrections de spec).
2. Extrais au plus 3 leçons RÉUTILISABLES pour de futurs tickets : erreur récurrente d'un agent, piège technique Unity/C#/LDtk/pixel art/AIDP, procédure qui a marché après échec. Ignore ce qui est propre à ce ticket (noms de classes, valeurs ponctuelles) et ce qui relève de la mémoire AIDP (décisions projet).
3. Pour chaque leçon : `skills_list`, puis `skill_view` de la skill la plus proche (ex. unity-csharp-dev, unity-issue-workflow, unity-audit, pixel-*, ldtk, map-*, pixelhood-*, aidp-flow-triage). Préfère `skill_manage` action `patch` d'une skill existante (une règle impérative + pourquoi, sans récit ni numéro de ticket). Crée une skill seulement pour un workflow nouveau et récurrent. Ne supprime rien. Vérifie qu'une règle équivalente n'existe pas déjà.
4. Aucune leçon généralisable = aucune modification. C'est un résultat valide.
5. Écris ton rapport (leçons retenues, skills modifiées et pourquoi, leçons écartées) avec `write_file` dans `{report_path.as_posix()}`.

Réponse finale : une ligne JSON `{{"key": "{key}", "skills_changed": [...], "lessons": N}}`.
"""


class Lock:
    def __enter__(self):
        LOCK.parent.mkdir(parents=True, exist_ok=True)
        deadline = time.time() + LOCK_WAIT_S
        while True:
            try:
                self.fd = os.open(LOCK, os.O_CREAT | os.O_EXCL | os.O_WRONLY)
                os.write(self.fd, str(os.getpid()).encode())
                return self
            except FileExistsError:
                if time.time() - LOCK.stat().st_mtime > 3600:  # verrou orphelin
                    LOCK.unlink(missing_ok=True)
                    continue
                if time.time() > deadline:
                    raise TimeoutError("verrou d'apprentissage occupé")
                time.sleep(10)

    def __exit__(self, *exc):
        os.close(self.fd)
        LOCK.unlink(missing_ok=True)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--key")
    ap.add_argument("--flow")
    ap.add_argument("--status")
    ap.add_argument("--dry-run", action="store_true", help="affiche le prompt sans lancer Hermes")
    args = ap.parse_args()
    # Lancé par le daemon, la sortie est en cp1252 sous Windows : un seul « → » ferait échouer le run.
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")

    payload = read_context(args)
    key, flow, status = payload.get("key"), payload.get("flow") or "?", payload.get("status") or "?"
    if not key:
        log("pas de clé de ticket : rien à faire")
        return 0
    if status in SKIP_STATUSES or flow in SKIP_FLOWS:
        log(f"{key} ignoré (flow={flow}, status={status})")
        return 0

    index = index_artifacts(key)
    stamp = dt.datetime.now().strftime("%Y%m%d-%H%M%S")
    report_path = REPORT_DIR / f"{key}-{flow}-{stamp}.md"
    prompt = build_prompt(payload, index, report_path)
    if args.dry_run:
        print(prompt)
        return 0

    hermes = os.environ.get("AIDP_HERMES_BIN") or shutil.which("hermes") or "hermes"
    REPORT_DIR.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ)
    for var in ("AIDP_RUN", "AIDP_STAGE", "AIDP_READ_ONLY", "AIDP_STAGE_DIR"):
        env.pop(var, None)
    env["AIDP_VAULT"] = str(VAULT)
    rc = 1
    with Lock():
        for provider, model in ROUTES:
            started = time.time()
            cmd = [
                hermes, "chat", "--oneshot", "--query-file", "-", "--yolo", "--source", "tool",
                "--toolsets", TOOLSETS,
                "--max-turns", MAX_TURNS, "--run-budget", RUN_BUDGET, "--reasoning", REASONING,
                "--provider", provider, "-m", model, f"--profile={PROFILE}",
            ]
            log(f"apprentissage {key} ({flow}, {status}) via {PROFILE}/{provider}/{model}")
            proc = subprocess.run(cmd, input=prompt, text=True, encoding="utf-8", errors="replace",
                                  capture_output=True, env=env, cwd=str(VAULT))
            tail = (proc.stdout or "")[-1500:]
            ok = proc.returncode == 0 and '"skills_changed"' in (proc.stdout or "")
            with LEDGER.open("a", encoding="utf-8") as fh:
                fh.write(json.dumps({"at": stamp, "key": key, "flow": flow, "status": status,
                                     "route": f"{provider}:{model}", "exit": proc.returncode, "ok": ok,
                                     "seconds": round(time.time() - started), "report": report_path.as_posix(),
                                     "tail": tail[-400:]}, ensure_ascii=False) + "\n")
            print(tail)
            if ok:
                return 0
            print((proc.stderr or "")[-1500:], file=sys.stderr)
            log(f"échec via {provider}/{model} (exit {proc.returncode}), route suivante")
            rc = proc.returncode or 1
    return rc


if __name__ == "__main__":
    sys.exit(main())
