#!/usr/bin/env python3
"""Suivi quasi automatique des nouveaux modèles Claude et Gemini (Hermes + AIDP).

Sous-commandes :
    check   (défaut) Met à jour les prix depuis le cache puis détecte les remplacements ; stdout vide si rien de nouveau.
    apply   [--map ancien=nouveau ...] [--dry-run] [--skip-test] Teste puis applique.
    ignore  Marque la proposition courante comme ignorée.
    install Copie le script dans %LOCALAPPDATA%/hermes/scripts/ et crée le cron quotidien.
    init-prices  Initialise ~/.aidp/model-prices.json depuis l'asset et pose AIDP_MODEL_PRICES.

Les familles Claude sont lues depuis le champ `family` du cache (avec repli sur claude-<famille>-<maj>[-<min>]).
Stdlib Python (+ PyYAML déjà présent dans l'env Hermes pour lire/valider config.yaml).
Écriture config.yaml via `hermes config set <clé> <json>` sur la valeur entière.
"""
from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HIDDEN = {"creationflags": subprocess.CREATE_NO_WINDOW} if os.name == "nt" else {}
EFFORTS = ("low", "medium", "high", "xhigh")
EFFORT_RE = re.compile(rf"^(.+)-({'|'.join(EFFORTS)})$")
CLAUDE_RE = re.compile(r"^claude-([a-z]+)-(\d+)(?:-(\d+))?$")
GEMINI_VER_RE = re.compile(r"^gemini-(\d+)(?:\.(\d+))?-([a-z]+)$")
GEMINI_CODE_RE = re.compile(r"^gemini-([a-z]+)$")
GEMINI_SKIP_RE = re.compile(r"(orchestrator|embedding|image|tts|live|translate|preview|latest|robotics)")

AIDP_PROVIDERS = (
    ("hermes-claude", "anthropic", False),
    ("hermes-agy", "antigravity", True),
)
ANTHROPIC_PROVIDERS = {"anthropic"} | {p for p, c, _ in AIDP_PROVIDERS if c == "anthropic"}
AGY_PROVIDERS = {"antigravity", "antigravity-oauth", "antigravity-subscription-directsdk"} | {
    p for p, c, _ in AIDP_PROVIDERS if c == "antigravity"
}

STATUS_PENDING = "pending"
STATUS_APPLYING = "applying"
STATUS_FAILED = "failed"
STATUS_APPLIED = "applied"
STATUS_IGNORED = "ignored"

CRON_NAME = "model-bump"
CRON_SCHEDULE = os.environ.get("MODEL_BUMP_SCHEDULE", "0 9 * * *")
CRON_DELIVER = os.environ.get("MODEL_BUMP_DELIVER", "bot-chat")


PROPOSAL_FILE_NAME = "model-bump-proposal.json"


def resolve_paths() -> dict[str, Path]:
    local_app = Path(os.environ.get("LOCALAPPDATA") or (Path.home() / "AppData" / "Local"))
    hermes_home = Path(
        os.environ.get("MODEL_BUMP_HERMES_HOME")
        or os.environ.get("HERMES_HOME")
        or (local_app / "hermes")
    )
    aidp_home = Path(os.environ.get("MODEL_BUMP_AIDP_HOME") or (Path.home() / ".aidp"))
    env_gateway = os.environ.get("AIDP_GATEWAY_DIR")
    gateway_dir = Path(env_gateway) if env_gateway else (aidp_home / "gateway")
    asset_candidates = [
        Path(os.environ["MODEL_BUMP_ASSET_PRICES"]) if os.environ.get("MODEL_BUMP_ASSET_PRICES") else None,
        Path(__file__).resolve().parents[2] / "src" / "aidp" / "crates" / "aidp-core" / "assets" / "model-prices.json",
        Path("D:/AIDP/src/aidp/crates/aidp-core/assets/model-prices.json"),
    ]
    asset = next((p for p in asset_candidates if p and p.is_file()), asset_candidates[2])
    return {
        "hermes_home": hermes_home,
        "config_yaml": hermes_home / "config.yaml",
        "models_cache": hermes_home / "models_dev_cache.json",
        "state_file": hermes_home / "cache" / "model_bump_state.json",
        "backup_dir": hermes_home / "cache" / "model_bump_backups",
        "scripts_dir": hermes_home / "scripts",
        "aidp_home": aidp_home,
        "aidp_config": aidp_home / "config.json",
        "aidp_prices": aidp_home / "model-prices.json",
        "gateway_dir": gateway_dir,
        "proposal_file": gateway_dir / PROPOSAL_FILE_NAME,
        "asset_prices": asset,
    }


def hermes_bin() -> str:
    return os.environ.get("AIDP_HERMES_BIN") or shutil.which("hermes") or "hermes"


def agy_bin() -> str:
    return os.environ.get("MODEL_BUMP_AGY_BIN") or "D:/DevTools/agy/agy"


def _load_yaml(path: Path) -> dict:
    import yaml

    data = yaml.safe_load(path.read_text(encoding="utf-8"))
    return data if isinstance(data, dict) else {}


def _load_json(path: Path, default=None):
    if not path.is_file():
        return {} if default is None else default
    return json.loads(path.read_text(encoding="utf-8"))


def _write_json(path: Path, data: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    os.replace(tmp, path)


def split_effort(model_id: str) -> tuple[str, str]:
    m = EFFORT_RE.match(model_id)
    if m:
        return m.group(1), m.group(2)
    return model_id, ""


def parse_claude(
    model_id: str,
    cache_models: dict[str, dict] | None = None,
) -> tuple[str, tuple[int, int]] | None:
    base, _ = split_effort(model_id)
    m = CLAUDE_RE.match(base)
    if not m:
        return None
    major = int(m.group(2))
    minor = int(m.group(3)) if m.group(3) is not None else 0
    fam = m.group(1)
    if cache_models:
        raw_fam = (cache_models.get(base) or {}).get("family")
        if isinstance(raw_fam, str) and raw_fam.strip():
            fam = raw_fam.strip().lower().removeprefix("claude-")
    return fam, (major, minor)


def parse_gemini(model_id: str) -> tuple[str, tuple[int, int] | None] | None:
    base, _ = split_effort(model_id)
    if not base.startswith("gemini-") or GEMINI_SKIP_RE.search(base):
        return None
    m = GEMINI_VER_RE.match(base)
    if m:
        major = int(m.group(1))
        minor = int(m.group(2)) if m.group(2) is not None else 0
        return m.group(3), (major, minor)
    m = GEMINI_CODE_RE.match(base)
    if m:
        return m.group(1), None
    return None


def infer_provider(model_id: str, explicit: str | None = None) -> str:
    if explicit:
        if explicit in ANTHROPIC_PROVIDERS:
            return "anthropic"
        if explicit in AGY_PROVIDERS:
            return "antigravity"
        return explicit
    base, _ = split_effort(model_id)
    if base.startswith("claude-"):
        return "anthropic"
    if base.startswith("gemini-"):
        return "antigravity"
    return ""


def tier_key_for(model_id: str, cache_models: dict[str, dict] | None = None) -> str:
    base, _ = split_effort(model_id)
    c = parse_claude(base, cache_models)
    if c:
        fam, (maj, mn) = c
        return f"{fam}-{maj}-{mn}" if base.count("-") >= 3 or mn else f"{fam}-{maj}"
    return base


def model_label(
    model_id: str,
    agy_labels: dict[str, str],
    cache_models: dict[str, dict] | None = None,
) -> str:
    base, _ = split_effort(model_id)
    c = parse_claude(base, cache_models)
    if c:
        fam, (maj, mn) = c
        ver = f"{maj}.{mn}" if mn else f"{maj}"
        return f"{fam.capitalize()} {ver}"
    for raw_id, label in agy_labels.items():
        if split_effort(raw_id)[0] == base:
            return re.sub(r"\s*\((Low|Medium|High|XHigh)\)\s*$", "", label, flags=re.I).strip()
    return base


def fetch_agy_models() -> dict[str, str]:
    """Retourne {id: libellé} depuis `agy models`."""
    bin_path = agy_bin()
    try:
        proc = subprocess.run(
            [bin_path, "models"],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
            timeout=30, **HIDDEN,
        )
    except (OSError, subprocess.TimeoutExpired):
        return {}
    if proc.returncode != 0:
        return {}
    out: dict[str, str] = {}
    for line in (proc.stdout or "").splitlines():
        if "\t" not in line:
            continue
        mid, label = line.split("\t", 1)
        mid = mid.strip()
        if mid:
            out[mid] = label.strip()
    return out


def load_cache_models(cache_path: Path) -> tuple[dict[str, dict], dict[str, dict]]:
    data = _load_json(cache_path, default={})
    anthropic = (data.get("anthropic") or {}).get("models") or {}
    google = (data.get("google") or {}).get("models") or {}
    return anthropic, google


def _price_dict(model_id: str, cache_models: dict[str, dict]) -> dict[str, float] | None:
    base, _ = split_effort(model_id)
    entry = cache_models.get(base) or {}
    cost = entry.get("cost") or {}
    if "input" not in cost or "output" not in cost:
        return None
    return {"input": float(cost["input"]), "output": float(cost["output"])}


def _price_summary(model_id: str, cache_models: dict[str, dict]) -> str:
    price = _price_dict(model_id, cache_models)
    if price is None:
        return "prix absent"
    return f"in={price['input']} out={price['output']}"


def _release_date(model_id: str, cache_models: dict[str, dict]) -> str:
    base, _ = split_effort(model_id)
    return str((cache_models.get(base) or {}).get("release_date") or "?")


def _now_iso() -> str:
    return dt.datetime.now(dt.timezone.utc).isoformat()


def collect_refs(cfg_yaml: dict, aidp_cfg: dict) -> list[dict]:
    """Liste toutes les occurrences ciblées dans config.yaml et ~/.aidp/config.json."""
    refs: list[dict] = []

    model_sec = cfg_yaml.get("model") or {}
    if isinstance(model_sec, dict) and model_sec.get("default"):
        refs.append({
            "file": "hermes/config.yaml",
            "location": "model.default",
            "provider": infer_provider(model_sec["default"], model_sec.get("provider")),
            "model": model_sec["default"],
            "agy_only": infer_provider(model_sec["default"], model_sec.get("provider")) == "antigravity",
        })

    for idx, fb in enumerate(cfg_yaml.get("fallback_providers") or []):
        if isinstance(fb, dict) and fb.get("model"):
            prov = infer_provider(fb["model"], fb.get("provider"))
            refs.append({
                "file": "hermes/config.yaml",
                "location": f"fallback_providers[{idx}]",
                "provider": prov,
                "model": fb["model"],
                "agy_only": prov == "antigravity",
            })

    options = (((cfg_yaml.get("delegation") or {}).get("backends") or {}).get("model_map") or {}).get("options") or []
    for opt in options:
        if not isinstance(opt, dict):
            continue
        name = opt.get("name", "?")
        if opt.get("model"):
            prov = infer_provider(opt["model"], opt.get("provider"))
            refs.append({
                "file": "hermes/config.yaml",
                "location": f"model_map.{name}",
                "provider": prov,
                "model": opt["model"],
                "agy_only": prov == "antigravity",
            })
        for fidx, fb in enumerate(opt.get("fallback_providers") or []):
            if isinstance(fb, dict) and fb.get("model"):
                prov = infer_provider(fb["model"], fb.get("provider"))
                refs.append({
                    "file": "hermes/config.yaml",
                    "location": f"model_map.{name}.fallback[{fidx}]",
                    "provider": prov,
                    "model": fb["model"],
                    "agy_only": prov == "antigravity",
                })

    for mid in (cfg_yaml.get("agent") or {}).get("reasoning_overrides") or {}:
        prov = infer_provider(mid)
        refs.append({
            "file": "hermes/config.yaml",
            "location": f"agent.reasoning_overrides.{mid}",
            "provider": prov,
            "model": mid,
            "agy_only": False,
        })

    providers = aidp_cfg.get("providers") or {}
    for pname, prov_canon, is_agy in AIDP_PROVIDERS:
        p = providers.get(pname) or {}
        for item in p.get("catalog") or []:
            if isinstance(item, dict) and item.get("id"):
                refs.append({
                    "file": ".aidp/config.json",
                    "location": f"providers.{pname}.catalog",
                    "provider": prov_canon,
                    "model": item["id"],
                    "agy_only": is_agy,
                })
        for tier, mid in (p.get("models") or {}).items():
            if isinstance(mid, str) and mid:
                refs.append({
                    "file": ".aidp/config.json",
                    "location": f"providers.{pname}.models.{tier}",
                    "provider": prov_canon,
                    "model": mid,
                    "agy_only": is_agy,
                })
    return refs


def find_best_claude(cur_id: str, anthropic_models: dict[str, dict], agy_ids: set[str] | None = None) -> str | None:
    parsed = parse_claude(cur_id, anthropic_models)
    if not parsed:
        return None
    cur_fam, cur_ver = parsed
    _, effort = split_effort(cur_id)
    best: tuple[tuple[int, int], str] | None = None
    candidates = agy_ids if agy_ids is not None else set(anthropic_models.keys())
    for cand_id in candidates:
        cp = parse_claude(cand_id, anthropic_models)
        if not cp:
            continue
        fam, ver = cp
        cand_base, cand_effort = split_effort(cand_id)
        if fam != cur_fam or ver <= cur_ver:
            continue
        if effort and cand_effort != effort:
            continue
        if not effort and cand_effort:
            continue
        if agy_ids is None and cand_base not in anthropic_models:
            continue
        if best is None or ver > best[0]:
            best = (ver, cand_id)
    return best[1] if best else None


def find_best_gemini(cur_id: str, agy_ids: set[str]) -> str | None:
    parsed = parse_gemini(cur_id)
    if not parsed:
        return None
    cur_series, cur_ver = parsed
    if cur_ver is None:
        # Nom de code sans numéro de version : jamais d'ordre automatique.
        return None
    _, effort = split_effort(cur_id)
    best: tuple[tuple[int, int], str] | None = None
    for cand_id in agy_ids:
        cp = parse_gemini(cand_id)
        if not cp:
            continue
        series, ver = cp
        _, cand_effort = split_effort(cand_id)
        if series != cur_series or ver is None or ver <= cur_ver:
            continue
        if cand_effort != effort:
            continue
        if best is None or ver > best[0]:
            best = (ver, cand_id)
    return best[1] if best else None


def detect_proposals(
    cfg_yaml: dict,
    aidp_cfg: dict,
    anthropic_models: dict[str, dict],
    google_models: dict[str, dict],
    agy_models: dict[str, str],
    manual_map: dict[str, str] | None = None,
) -> tuple[list[dict], list[dict]]:
    """Retourne (remplacements, nouveaux_noms_de_code_gemini)."""
    refs = collect_refs(cfg_yaml, aidp_cfg)
    agy_ids = set(agy_models.keys())
    manual_map = manual_map or {}

    # Index : (old_id, provider, agy_only) -> list of locations
    grouped: dict[tuple[str, str, bool], list[dict]] = {}
    known_gemini_series: set[str] = set()
    for r in refs:
        g = parse_gemini(r["model"])
        if g:
            known_gemini_series.add(g[0])
        key = (r["model"], r["provider"], r["agy_only"])
        grouped.setdefault(key, []).append(r)

    replacements: list[dict] = []
    merged: dict[tuple[str, str, str], dict] = {}
    for (old_id, provider, agy_only), occs in sorted(grouped.items()):
        new_id: str | None = None
        if old_id in manual_map:
            cand = manual_map[old_id]
            if agy_only and cand not in agy_ids:
                continue
            new_id = cand
        elif provider == "anthropic":
            if agy_only:
                # Sur hermes-agy, uniquement si confirmé disponible par `agy models`.
                new_id = find_best_claude(old_id, anthropic_models, agy_ids=agy_ids)
            else:
                new_id = find_best_claude(old_id, anthropic_models, agy_ids=None)
        elif provider == "antigravity":
            new_id = find_best_gemini(old_id, agy_ids)
        if not new_id or new_id == old_id:
            continue
        cache_src = anthropic_models if parse_claude(new_id, anthropic_models) else google_models
        mk = (old_id, new_id, provider)
        if mk not in merged:
            merged[mk] = {
                "old": old_id,
                "new": new_id,
                "provider": provider,
                "agy_only": agy_only,
                "targets": [],
                "old_price": _price_summary(old_id, cache_src),
                "new_price": _price_summary(new_id, cache_src),
                "release_date": _release_date(new_id, cache_src),
                "manual": old_id in manual_map,
            }
        else:
            merged[mk]["agy_only"] = merged[mk]["agy_only"] and agy_only
        for o in occs:
            merged[mk]["targets"].append(f"{o['file']}:{o['location']}")

    for item in merged.values():
        item["targets"] = sorted(set(item["targets"]))
        replacements.append(item)

    # Nouveaux noms de code / séries Gemini présents dans agy mais absents des configs.
    seen_series: dict[str, str] = {}
    for aid in sorted(agy_ids):
        g = parse_gemini(aid)
        if not g:
            continue
        series, _ = g
        if series in known_gemini_series or series in seen_series:
            continue
        base, _ = split_effort(aid)
        seen_series[series] = base
    new_codenames = [
        {
            "id": base,
            "series": series,
            "provider": "antigravity",
            "price": _price_summary(base, google_models),
            "price_data": _price_dict(base, google_models),
            "release_date": _release_date(base, google_models),
            "replaceable": sorted({r["model"] for r in refs if r["provider"] == "antigravity"}),
        }
        for series, base in sorted(seen_series.items())
    ]
    for item in replacements:
        cache_src = anthropic_models if parse_claude(item["new"], anthropic_models) else google_models
        item["old_price_data"] = _price_dict(item["old"], cache_src)
        item["new_price_data"] = _price_dict(item["new"], cache_src)
    return replacements, new_codenames


def proposals_signature(replacements: list[dict], new_codenames: list[dict]) -> str:
    payload = {
        "replacements": [(r["old"], r["new"], r["provider"], r["targets"]) for r in replacements],
        "codenames": [c["id"] for c in new_codenames],
    }
    raw = json.dumps(payload, sort_keys=True, ensure_ascii=False)
    return hashlib.sha256(raw.encode("utf-8")).hexdigest()[:16]


def format_report(replacements: list[dict], new_codenames: list[dict]) -> str:
    lines: list[str] = []
    if replacements:
        lines.append("Mises à jour modèles proposées :")
        for r in replacements:
            tag = " (map)" if r.get("manual") else ""
            lines.append(
                f"- {r['provider']}: {r['old']} -> {r['new']}{tag} "
                f"[{r['release_date']}] ({r['old_price']} -> {r['new_price']})"
            )
            for t in r["targets"]:
                lines.append(f"    {t}")
    if new_codenames:
        if lines:
            lines.append("")
        lines.append("Nouveaux modèles Gemini (nouveau, à choisir avec --map) :")
        for c in new_codenames:
            lines.append(f"- {c['id']} [{c['release_date']}] ({c['price']}) — nouveau, à choisir avec --map")
    if lines:
        script_path = (resolve_paths()["scripts_dir"] / "model_bump.py").as_posix()
        lines.append("")
        lines.append(f"Commande pour appliquer : python \"{script_path}\" apply")
        lines.append("Ne rien appliquer sans le go de l'utilisateur.")
    return "\n".join(lines)


def test_model(provider: str, model: str, timeout: int = 90) -> tuple[bool, str]:
    cmd = [
        hermes_bin(), "chat", "--oneshot", "-Q",
        "--provider", provider, "-m", model, "-q", "réponds OK",
    ]
    try:
        proc = subprocess.run(
            cmd, capture_output=True, text=True, encoding="utf-8", errors="replace",
            timeout=timeout, **HIDDEN,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return False, str(exc)
    out = (proc.stdout or "").strip()
    ok = proc.returncode == 0 and "ok" in out.lower()
    detail = out[-200:] if ok else ((proc.stderr or out)[-200:] or f"exit {proc.returncode}")
    return ok, detail


def build_prices_data(
    asset_path: Path,
    user_path: Path,
    model_ids: list[str],
    anthropic_models: dict[str, dict],
    google_models: dict[str, dict],
) -> tuple[dict, list[str], bool]:
    """Fusionne asset + fichier utilisateur + prix des modèles demandés.

    Retourne (data, missing_models, changed).
    """
    base = _load_json(asset_path, default={"pricing_version": "", "tiers": {}})
    existing = _load_json(user_path, default={}) if user_path.is_file() else {}
    tiers: dict[str, dict] = dict(base.get("tiers") or {})
    for k, v in (existing.get("tiers") or {}).items():
        tiers[k] = v
    prev_tiers = json.dumps(tiers, sort_keys=True)
    missing: list[str] = []
    missing_cache_read: list[str] = []
    missing_cache_write: list[str] = []
    for mid in model_ids:
        tkey = tier_key_for(mid, anthropic_models)
        base_id, _ = split_effort(mid)
        is_claude = base_id.startswith("claude-") or base_id in anthropic_models
        src = anthropic_models if is_claude else google_models
        entry = src.get(base_id)
        cost = (entry or {}).get("cost") or {}
        if "input" not in cost or "output" not in cost:
            missing.append(mid)
            continue
        inp = float(cost["input"])
        out = float(cost["output"])
        prev_row = tiers.get(tkey) if isinstance(tiers.get(tkey), dict) else {}
        if "cache_read" in cost:
            cache_read = float(cost["cache_read"])
        elif "cache_read" in prev_row:
            cache_read = float(prev_row["cache_read"])
        else:
            cache_read = 0.0
            missing_cache_read.append(mid)
        if "cache_write" in cost:
            cache_write_5m = float(cost["cache_write"])
        elif "cache_write_5m" in prev_row:
            cache_write_5m = float(prev_row["cache_write_5m"])
        elif is_claude:
            cache_write_5m = round(inp * 1.25, 6)
        else:
            cache_write_5m = 0.0
            missing_cache_write.append(mid)
        if is_claude:
            cache_write_1h = round(inp * 2.0, 6)
        elif "cache_write_1h" in prev_row:
            cache_write_1h = float(prev_row["cache_write_1h"])
        else:
            cache_write_1h = 0.0
        tiers[tkey] = {
            "input": inp,
            "output": out,
            "cache_write_5m": cache_write_5m,
            "cache_write_1h": cache_write_1h,
            "cache_read": cache_read,
        }
    if missing_cache_read or missing_cache_write:
        parts = []
        if missing_cache_read:
            parts.append(f"cache_read: {', '.join(missing_cache_read)}")
        if missing_cache_write:
            parts.append(f"cache_write: {', '.join(missing_cache_write)}")
        print(f"[model_bump] champs de cache absents (mis à 0) — {' ; '.join(parts)}", file=sys.stderr)
    today = dt.date.today().isoformat()
    prev_ver = str(existing.get("pricing_version") or base.get("pricing_version") or "")
    changed = (json.dumps(tiers, sort_keys=True) != prev_tiers) or (not user_path.is_file())
    new_ver = prev_ver
    if changed or not prev_ver:
        if prev_ver == today:
            new_ver = f"{today}-r1"
        elif prev_ver.startswith(f"{today}-r"):
            try:
                n = int(prev_ver.rsplit("-r", 1)[1]) + 1
                new_ver = f"{today}-r{n}"
            except ValueError:
                new_ver = f"{today}-r1"
        else:
            new_ver = today
    return {"pricing_version": new_ver, "tiers": tiers}, missing, changed


def set_user_env_if_missing(name: str, value: str) -> bool:
    if os.environ.get("MODEL_BUMP_AIDP_HOME") or os.environ.get("MODEL_BUMP_HERMES_HOME"):
        return False
    if os.environ.get(name):
        return False
    if os.name != "nt":
        return False
    proc = subprocess.run(
        ["powershell.exe", "-NoProfile", "-Command", f"[Environment]::GetEnvironmentVariable('{name}','User')"],
        capture_output=True, text=True, encoding="utf-8", errors="replace", **HIDDEN,
    )
    if proc.returncode != 0 or (proc.stdout or "").strip():
        return False
    res = subprocess.run(["setx", name, value], capture_output=True, text=True, encoding="utf-8", errors="replace", **HIDDEN)
    return res.returncode == 0


def ensure_prices_env(prices_path: Path, stream=None) -> None:
    value = str(prices_path).replace("\\", "/")
    if set_user_env_if_missing("AIDP_MODEL_PRICES", value):
        print(f"[model_bump] AIDP_MODEL_PRICES posée -> {value}", file=stream or sys.stdout)


def sync_prices_from_cache(
    paths: dict[str, Path],
    anthropic_models: dict[str, dict],
    google_models: dict[str, dict],
) -> None:
    cache_path = paths["models_cache"]
    if not cache_path.is_file():
        print(f"[model_bump] cache absent, prix non mis à jour : {cache_path}", file=sys.stderr)
        return
    if not anthropic_models and not google_models:
        print(f"[model_bump] cache vide, prix non mis à jour : {cache_path}", file=sys.stderr)
        return
    priced_ids = sorted({
        mid
        for prefix, src in (("claude-", anthropic_models), ("gemini-", google_models))
        for mid, entry in src.items()
        if mid.startswith(prefix)
        and isinstance(entry, dict)
        and isinstance(entry.get("cost"), dict)
        and "input" in entry["cost"]
        and "output" in entry["cost"]
    })
    if not priced_ids:
        print(f"[model_bump] aucun prix Claude/Gemini dans le cache : {cache_path}", file=sys.stderr)
        return
    try:
        prices_data, _missing, changed = build_prices_data(
            paths["asset_prices"], paths["aidp_prices"], priced_ids, anthropic_models, google_models
        )
        if changed:
            _write_json(paths["aidp_prices"], prices_data)
        ensure_prices_env(paths["aidp_prices"], stream=sys.stderr)
    except (OSError, ValueError, TypeError, AttributeError) as exc:
        print(f"[model_bump] erreur mise à jour prix (détection poursuivie) : {exc}", file=sys.stderr)


def rewrite_hermes_keys(cfg_yaml: dict, mapping: dict[tuple[str, str], str]) -> dict[str, object]:
    """Calcule les clés modifiées de config.yaml. mapping = {(old_model, provider): new_model}."""
    updates: dict[str, object] = {}

    model_sec = cfg_yaml.get("model") or {}
    if isinstance(model_sec, dict) and model_sec.get("default"):
        cur = model_sec["default"]
        prov = infer_provider(cur, model_sec.get("provider"))
        if (cur, prov) in mapping:
            updates["model.default"] = mapping[(cur, prov)]

    fbs = cfg_yaml.get("fallback_providers")
    if isinstance(fbs, list) and fbs:
        new_fbs = [dict(x) if isinstance(x, dict) else x for x in fbs]
        changed = False
        for fb in new_fbs:
            if isinstance(fb, dict) and fb.get("model"):
                prov = infer_provider(fb["model"], fb.get("provider"))
                if (fb["model"], prov) in mapping:
                    fb["model"] = mapping[(fb["model"], prov)]
                    changed = True
        if changed:
            updates["fallback_providers"] = new_fbs

    options = (((cfg_yaml.get("delegation") or {}).get("backends") or {}).get("model_map") or {}).get("options")
    if isinstance(options, list) and options:
        new_opts = json.loads(json.dumps(options))
        changed = False
        for opt in new_opts:
            if not isinstance(opt, dict):
                continue
            if opt.get("model"):
                prov = infer_provider(opt["model"], opt.get("provider"))
                if (opt["model"], prov) in mapping:
                    opt["model"] = mapping[(opt["model"], prov)]
                    changed = True
            for fb in opt.get("fallback_providers") or []:
                if isinstance(fb, dict) and fb.get("model"):
                    prov = infer_provider(fb["model"], fb.get("provider"))
                    if (fb["model"], prov) in mapping:
                        fb["model"] = mapping[(fb["model"], prov)]
                        changed = True
        if changed:
            updates["delegation.backends.model_map.options"] = new_opts

    overrides = (cfg_yaml.get("agent") or {}).get("reasoning_overrides")
    if isinstance(overrides, dict) and overrides:
        new_ov: dict[str, object] = {}
        changed = False
        for k, v in overrides.items():
            prov = infer_provider(k)
            nk = mapping.get((k, prov), k)
            if nk != k:
                changed = True
            new_ov[nk] = v
        if changed:
            updates["agent.reasoning_overrides"] = new_ov

    return updates


def rewrite_aidp_config(
    aidp_cfg: dict,
    mapping: dict[tuple[str, str], str],
    agy_labels: dict[str, str],
    agy_ids: set[str],
) -> tuple[dict, bool]:
    new_cfg = json.loads(json.dumps(aidp_cfg))
    providers = new_cfg.get("providers") or {}
    changed = False
    for pname, prov, is_agy in AIDP_PROVIDERS:
        p = providers.get(pname)
        if not isinstance(p, dict):
            continue
        for item in p.get("catalog") or []:
            if not isinstance(item, dict) or not item.get("id"):
                continue
            oid = item["id"]
            nid = mapping.get((oid, prov))
            if not nid or nid == oid:
                continue
            if is_agy and nid not in agy_ids:
                # Vérifie aussi la base sans effort
                if not any(split_effort(a)[0] == split_effort(nid)[0] for a in agy_ids):
                    continue
            item["id"] = nid
            item["label"] = model_label(nid, agy_labels)
            changed = True
        models = p.get("models") or {}
        for tier, oid in list(models.items()):
            nid = mapping.get((oid, prov))
            if not nid or nid == oid:
                continue
            if is_agy and nid not in agy_ids:
                continue
            models[tier] = nid
            changed = True
    return new_cfg, changed


def _backup_file(path: Path, backup_dir: Path, stamp: str) -> Path | None:
    if not path.is_file():
        return None
    backup_dir.mkdir(parents=True, exist_ok=True)
    dst = backup_dir / f"{stamp}-{path.name}"
    shutil.copy2(path, dst)
    return dst


def build_proposal_payload(sig: str, replacements: list[dict], codenames: list[dict]) -> dict:
    now = _now_iso()
    return {
        "id": sig,
        "createdAt": now,
        "updatedAt": now,
        "status": STATUS_PENDING,
        "message": None,
        "changes": [
            {
                "old": r["old"],
                "new": r["new"],
                "provider": r["provider"],
                "oldPrice": r.get("old_price_data"),
                "newPrice": r.get("new_price_data"),
                "releaseDate": None if r.get("release_date") in (None, "?") else r["release_date"],
            }
            for r in replacements
        ],
        "codenames": [
            {
                "id": c["id"],
                "series": c["series"],
                "provider": c.get("provider", "antigravity"),
                "price": c.get("price_data"),
                "releaseDate": None if c.get("release_date") in (None, "?") else c["release_date"],
                "replaceable": list(c.get("replaceable") or []),
            }
            for c in codenames
        ],
    }


def _update_proposal_status(proposal_path: Path, status: str, message: str | None = None) -> None:
    if not proposal_path.is_file():
        return
    data = _load_json(proposal_path, default={})
    if not isinstance(data, dict) or not data.get("id"):
        return
    data["status"] = status
    data["message"] = message
    data["updatedAt"] = _now_iso()
    _write_json(proposal_path, data)


def _normalize_manual_map(manual_map: dict[str, str], agy_ids: set[str]) -> dict[str, str]:
    out: dict[str, str] = {}
    for old_id, new_id in manual_map.items():
        if new_id in agy_ids or parse_claude(new_id):
            out[old_id] = new_id
            continue
        _, effort = split_effort(old_id)
        if effort and f"{new_id}-{effort}" in agy_ids:
            out[old_id] = f"{new_id}-{effort}"
        else:
            out[old_id] = new_id
    return out


def cmd_check(args: argparse.Namespace) -> int:
    paths = resolve_paths()
    cfg_yaml = _load_yaml(paths["config_yaml"]) if paths["config_yaml"].is_file() else {}
    aidp_cfg = _load_json(paths["aidp_config"], default={})
    try:
        anthropic, google = load_cache_models(paths["models_cache"])
    except (OSError, ValueError) as exc:
        print(f"[model_bump] cache illisible, prix non mis à jour : {exc}", file=sys.stderr)
        anthropic, google = {}, {}
    else:
        sync_prices_from_cache(paths, anthropic, google)
    agy_models = fetch_agy_models()
    replacements, codenames = detect_proposals(cfg_yaml, aidp_cfg, anthropic, google, agy_models)
    if not replacements and not codenames:
        return 0
    sig = proposals_signature(replacements, codenames)
    existing_prop = _load_json(paths["proposal_file"], default={})
    if args.reset_state or existing_prop.get("id") != sig:
        _write_json(paths["proposal_file"], build_proposal_payload(sig, replacements, codenames))
    state = _load_json(paths["state_file"], default={})
    if not args.reset_state and state.get("last_signature") == sig:
        return 0
    print(format_report(replacements, codenames))
    _write_json(paths["state_file"], {
        "last_signature": sig,
        "checked_at": _now_iso(),
    })
    return 0


def cmd_ignore(_args: argparse.Namespace) -> int:
    paths = resolve_paths()
    proposal_path = paths["proposal_file"]
    if not proposal_path.is_file():
        print("Aucune proposition à ignorer.")
        return 0
    data = _load_json(proposal_path, default={})
    pid = data.get("id")
    _update_proposal_status(proposal_path, STATUS_IGNORED, None)
    if pid:
        _write_json(paths["state_file"], {
            "last_signature": pid,
            "checked_at": _now_iso(),
        })
    print(f"Proposition ignorée : {pid}")
    return 0


def parse_manual_map(items: list[str] | None) -> dict[str, str]:
    out: dict[str, str] = {}
    for raw in items or []:
        if "=" not in raw:
            raise ValueError(f"--map invalide (attendu ancien=nouveau) : {raw}")
        old, new = raw.split("=", 1)
        out[old.strip()] = new.strip()
    return out


def cmd_apply(args: argparse.Namespace) -> int:
    paths = resolve_paths()
    cfg_yaml = _load_yaml(paths["config_yaml"]) if paths["config_yaml"].is_file() else {}
    aidp_cfg = _load_json(paths["aidp_config"], default={})
    anthropic, google = load_cache_models(paths["models_cache"])
    agy_models = fetch_agy_models()
    manual_map = _normalize_manual_map(parse_manual_map(args.map), set(agy_models.keys()))
    if not args.dry_run:
        _update_proposal_status(paths["proposal_file"], STATUS_APPLYING, None)
    replacements, _ = detect_proposals(cfg_yaml, aidp_cfg, anthropic, google, agy_models, manual_map=manual_map)
    if not replacements:
        msg = "Aucun remplacement à appliquer."
        if not args.dry_run:
            _update_proposal_status(paths["proposal_file"], STATUS_FAILED, msg)
        print(msg)
        return 0

    # Teste chaque nouveau modèle (provider, new) une seule fois.
    approved_pairs: dict[tuple[str, str], str] = {}
    failed: list[str] = []
    tested: dict[tuple[str, str], bool] = {}
    for r in replacements:
        tk = (r["provider"], r["new"])
        if args.dry_run or args.skip_test:
            ok = True
        elif tk in tested:
            ok = tested[tk]
        else:
            ok, detail = test_model(r["provider"], r["new"])
            tested[tk] = ok
            if not ok:
                failed.append(f"{r['provider']}:{r['new']} ({detail})")
                print(f"[model_bump] ÉCHEC test {r['provider']}:{r['new']} — ignoré : {detail}", file=sys.stderr)
        if ok:
            approved_pairs[(r["old"], r["provider"])] = r["new"]

    if not approved_pairs:
        msg = "; ".join(failed) if failed else "Aucun modèle validé ; aucune modification écrite."
        if not args.dry_run:
            _update_proposal_status(paths["proposal_file"], STATUS_FAILED, msg)
        print("Aucun modèle validé ; aucune modification écrite.")
        return 1

    hermes_updates = rewrite_hermes_keys(cfg_yaml, approved_pairs)
    new_aidp_cfg, aidp_changed = rewrite_aidp_config(aidp_cfg, approved_pairs, agy_models, set(agy_models.keys()))
    new_model_ids = sorted(set(approved_pairs.values()))
    prices_data, missing_prices, prices_changed = build_prices_data(
        paths["asset_prices"], paths["aidp_prices"], new_model_ids, anthropic, google
    )
    for m in missing_prices:
        print(f"[model_bump] prix absent pour {m} (non inventé)", file=sys.stderr)

    if args.dry_run:
        print("DRY-RUN :")
        print("  config.yaml clés :", list(hermes_updates.keys()))
        print("  .aidp/config.json modifié :", aidp_changed)
        print("  .aidp/model-prices.json modifié :", prices_changed)
        return 0

    stamp = dt.datetime.now().strftime("%Y%m%d-%H%M%S")
    b_yaml = _backup_file(paths["config_yaml"], paths["backup_dir"], stamp)
    b_aidp = _backup_file(paths["aidp_config"], paths["backup_dir"], stamp)
    b_prices = _backup_file(paths["aidp_prices"], paths["backup_dir"], stamp)
    sub_env = {**os.environ, "HERMES_HOME": str(paths["hermes_home"])}

    try:
        for key, value in hermes_updates.items():
            encoded = json.dumps(value, ensure_ascii=False)
            proc = subprocess.run(
                [hermes_bin(), "config", "set", key, encoded],
                capture_output=True, text=True, encoding="utf-8", errors="replace", env=sub_env, **HIDDEN,
            )
            if proc.returncode != 0:
                raise RuntimeError(f"hermes config set {key} échoué : {proc.stderr or proc.stdout}")
        if hermes_updates and paths["config_yaml"].is_file():
            _load_yaml(paths["config_yaml"])

        if aidp_changed:
            _write_json(paths["aidp_config"], new_aidp_cfg)
            _load_json(paths["aidp_config"])

        if prices_changed:
            _write_json(paths["aidp_prices"], prices_data)
            _load_json(paths["aidp_prices"])
    except Exception as exc:
        for orig, bak in ((paths["config_yaml"], b_yaml), (paths["aidp_config"], b_aidp), (paths["aidp_prices"], b_prices)):
            if bak and bak.is_file():
                shutil.copy2(bak, orig)
            elif orig.is_file():
                orig.unlink(missing_ok=True)
        print(f"[model_bump] ERREUR, restauré depuis sauvegardes : {exc}", file=sys.stderr)
        _update_proposal_status(paths["proposal_file"], STATUS_FAILED, str(exc))
        return 1

    ensure_prices_env(paths["aidp_prices"])

    if paths["state_file"].is_file():
        paths["state_file"].unlink(missing_ok=True)

    print(f"Appliqué : {len(approved_pairs)} remplacement(s), clés yaml={list(hermes_updates.keys())}, aidp={aidp_changed}, prices={prices_changed}.")
    if failed:
        msg = f"Ignorés (test échoué) : {', '.join(failed)}"
        _update_proposal_status(paths["proposal_file"], STATUS_FAILED, msg)
        print(msg)
        return 1
    _update_proposal_status(
        paths["proposal_file"],
        STATUS_APPLIED,
        f"{len(approved_pairs)} remplacement(s) appliqué(s).",
    )
    return 0


def cmd_init_prices(_args: argparse.Namespace) -> int:
    paths = resolve_paths()
    anthropic, google = load_cache_models(paths["models_cache"])
    prices_data, missing, changed = build_prices_data(paths["asset_prices"], paths["aidp_prices"], [], anthropic, google)
    if changed or not paths["aidp_prices"].is_file():
        _write_json(paths["aidp_prices"], prices_data)
        print(f"Écrit : {paths['aidp_prices']} (pricing_version={prices_data['pricing_version']}, tiers={len(prices_data['tiers'])})")
    else:
        print(f"Déjà présent : {paths['aidp_prices']}")
    for m in missing:
        print(f"[model_bump] prix absent : {m}", file=sys.stderr)
    ensure_prices_env(paths["aidp_prices"])
    return 0


def cmd_install(_args: argparse.Namespace) -> int:
    paths = resolve_paths()
    paths["scripts_dir"].mkdir(parents=True, exist_ok=True)
    src = Path(__file__).resolve()
    dst = paths["scripts_dir"] / "model_bump.py"
    if src != dst:
        shutil.copy2(src, dst)
    print(f"Copié : {dst}")

    listed = subprocess.run(
        [hermes_bin(), "cron", "list"],
        capture_output=True, text=True, encoding="utf-8", errors="replace", **HIDDEN,
    )
    if f"Name:      {CRON_NAME}" in (listed.stdout or "") or re.search(rf"Name:\s+{re.escape(CRON_NAME)}\b", listed.stdout or ""):
        print(f"Cron '{CRON_NAME}' déjà présent (idempotent).")
        return 0

    cmd = [
        hermes_bin(), "cron", "create", CRON_SCHEDULE,
        "--name", CRON_NAME,
        "--script", "model_bump.py",
        "--no-agent",
        "--deliver", CRON_DELIVER,
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", **HIDDEN)
    print((res.stdout or "").strip())
    if res.returncode != 0:
        print((res.stderr or "").strip(), file=sys.stderr)
        return res.returncode
    return 0


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors="replace")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd")

    p_check = sub.add_parser("check", help="Détecte les remplacements (stdout vide si rien de nouveau)")
    p_check.add_argument("--reset-state", action="store_true")

    p_apply = sub.add_parser("apply", help="Teste et applique les remplacements")
    p_apply.add_argument("--map", action="append", default=[], help="ancien=nouveau")
    p_apply.add_argument("--dry-run", action="store_true")
    p_apply.add_argument("--skip-test", action="store_true")

    sub.add_parser("ignore", help="Marque la proposition courante comme ignorée")
    sub.add_parser("install", help="Copie le script et crée le cron quotidien")
    sub.add_parser("init-prices", help="Initialise ~/.aidp/model-prices.json et AIDP_MODEL_PRICES")

    args = ap.parse_args(argv)
    cmd = args.cmd or "check"
    if cmd == "check":
        if not hasattr(args, "reset_state"):
            args.reset_state = False
        return cmd_check(args)
    if cmd == "apply":
        return cmd_apply(args)
    if cmd == "ignore":
        return cmd_ignore(args)
    if cmd == "install":
        return cmd_install(args)
    if cmd == "init-prices":
        return cmd_init_prices(args)
    return 1


if __name__ == "__main__":
    sys.exit(main())
