#!/bin/sh
# benchmark/emit-ab.sh — Lot T A/B emission harness.
#
# Proves a template edit did not change emitted behaviour by compiling every
# template's Workflow JS twice (once per invocation) and diffing the result
# after stripping the four things that vary for reasons unrelated to a
# template edit: the timestamped run id, the workspace root, the absolute
# resolved path of every skill, and (only in `--as` / `--variant` mode) the
# pipeline id. See `benchmark/README.md` for the full writeup and
# `benchmark/fixtures/emitted/README.md` for what the checked-in goldens are
# (review aids, not a CI gate).
#
# Windows: use emit-ab.ps1 instead — same three modes, same normalization,
# no Python dependency. This script targets a POSIX sh (Linux/macOS/WSL/Git
# Bash); it needs a `python3` or `python` on PATH plus ordinary coreutils
# (sh, sed is not actually required — normalization is done in the embedded
# Python driver for precision — but a plain `diff`/`git`/`mktemp` are).
#
# Usage:
#   emit-ab.sh <templates-dir> <out-dir> [--as PLACEHOLDER]
#     Emit every template discovered under <templates-dir> (excluding
#     templates/legacy/, same as `pipeline::discover`), using
#     benchmark/fixtures/template-inputs.json for inputs (an id missing from
#     the fixture gets `{}` — same fallback `no_bare_agent_in_any_template`
#     uses, which is why fragments with no fixture entry still emit).
#     Writes <out-dir>/<id>.norm.js for every discovered id, plus
#     <out-dir>/manifest.json. Raw (non-normalized) output is staged in a
#     scratch dir and discarded — <out-dir> only ever holds deterministic
#     content, so a plain `diff -r` between two <out-dir>s is meaningful.
#     --as PLACEHOLDER additionally normalizes the pipeline id itself
#     (needed to compare two DIFFERENT templates — see --variant below).
#
#   emit-ab.sh --variant <id>:<input>=<value>[,<input>=<value>...] \
#              --against <path-to-reference-template> <out-dir>
#     Emit <id> (resolved through discovery under templates-dir, defaulting
#     to <skill-root>/templates) with its fixture entry overridden by the
#     given input=value pairs, and the reference template at the given
#     explicit path with its own fixture entry (unmodified). Normalize BOTH
#     with --as REF and print their diff — this is the mode that proves an
#     R-DUP-1 consolidation (two templates whose bodies are identical modulo
#     input values). A value is parsed as JSON when possible (so
#     `jira_keys=["SQIPI-9"]` works for a `kind: list` input), else kept as
#     a raw string.
#
#   emit-ab.sh diff <dir-a> <dir-b>
#     Compare two directories previously produced by this script. Reads
#     manifest.json from both and REFUSES to compare (exit 3) when they
#     disagree on the aidp binary sha256 or AIDP_SKILL_ROOT — an empty diff
#     taken with two different binaries proves nothing. Otherwise diffs
#     every *.norm.js file pairwise and exits 0 iff there is no difference.
#
# Mandatory preconditions (both enforced by this script, not left to the
# caller): AIDP_SKILL_ROOT must name the skill checkout under test explicitly
# (there is no default: a silent fallback to the installed skill would
# validate the wrong templates and produce a lying green), and the aidp binary
# is AIDP_BIN, else the aidp on PATH. Both are recorded in manifest.json, so
# `diff` refuses to compare runs made with different ones.
set -eu

# ---------------------------------------------------------------------------
# Locate ourselves, python, and the aidp binary. Every path handed to aidp
# (workspace root, skill root, pipeline file) is resolved to an unambiguous
# absolute form here — on Git Bash `pwd -W` gives the drive-lettered Windows
# form so the same string round-trips correctly through a native aidp.exe;
# elsewhere `pwd -W` simply fails and we fall back to plain `pwd`.
# ---------------------------------------------------------------------------

die() { echo "emit-ab: $*" >&2; exit 1; }

usage() {
  sed -n '2,55p' "$0" | sed 's/^# \{0,1\}//'
  exit 2
}

abspath_dir() {
  # abspath_dir <existing-dir> -> absolute path, Windows-drive form when available.
  ( cd "$1" 2>/dev/null && { pwd -W 2>/dev/null || pwd; } ) || return 1
}

abspath_file() {
  # abspath_file <file-that-may-not-exist-yet-as-cwd> -> absolute path.
  d=$(dirname -- "$1")
  b=$(basename -- "$1")
  ad=$(abspath_dir "$d") || return 1
  case "$ad" in
    */) printf '%s%s\n' "$ad" "$b" ;;
    *) printf '%s/%s\n' "$ad" "$b" ;;
  esac
}

SCRIPT_DIR=$(abspath_dir "$(dirname -- "$0")") || die "cannot resolve script directory"
E2E_ROOT=$(abspath_dir "$SCRIPT_DIR/..") || die "cannot resolve the aidp-e2e root from $SCRIPT_DIR/.."
[ -n "${AIDP_SKILL_ROOT:-}" ] || die "set AIDP_SKILL_ROOT to the skill checkout under test (the directory holding templates/dev.yaml)"
SKILL_ROOT=$(abspath_dir "$AIDP_SKILL_ROOT") || die "AIDP_SKILL_ROOT=$AIDP_SKILL_ROOT is not a directory"
[ -f "$SKILL_ROOT/templates/dev.yaml" ] || die "$SKILL_ROOT does not look like a skill checkout (no templates/dev.yaml)"

PY=""
for c in python3 python py; do
  # `command -v` alone is not enough: on Windows, `python`/`python3` on PATH
  # can be the App Execution Alias stub that just prints a Microsoft Store
  # nag and exits nonzero when no real interpreter is installed. Only accept
  # a candidate that actually runs.
  if command -v "$c" >/dev/null 2>&1 && "$c" -c "import sys" >/dev/null 2>&1; then
    PY="$c"
    break
  fi
done
[ -n "$PY" ] || die "no working python3/python on PATH — required for JSON handling and normalization"

find_aidp_bin() {
  if [ -n "${AIDP_BIN:-}" ]; then
    [ -f "$AIDP_BIN" ] || die "AIDP_BIN=$AIDP_BIN does not exist"
    abspath_file "$AIDP_BIN"
    return 0
  fi
  on_path=$(command -v aidp 2>/dev/null) || return 1
  abspath_file "$on_path"
}

AIDP_BIN_RESOLVED=$(find_aidp_bin) || die "no aidp binary: set AIDP_BIN or put aidp on PATH (run the aidp repository's bootstrap)"

HOME_SKILLS_DIR=""
for h in "${USERPROFILE:-}" "${HOME:-}"; do
  [ -n "$h" ] || continue
  if [ -d "$h/.claude/skills" ]; then
    HOME_SKILLS_DIR=$(abspath_dir "$h/.claude/skills") || true
    break
  fi
done

# ---------------------------------------------------------------------------
# Dump the embedded Python driver (all three modes' real logic — see the
# module docstring in it for why normalization lives in Python and not sed).
# ---------------------------------------------------------------------------

DRIVER=$(mktemp 2>/dev/null || echo "${TMPDIR:-/tmp}/emit-ab-driver-$$.py")
case "$DRIVER" in *.py) : ;; *) mv "$DRIVER" "$DRIVER.py" 2>/dev/null && DRIVER="$DRIVER.py" || DRIVER="${DRIVER}.py" ;; esac
cleanup() { rm -f "$DRIVER" 2>/dev/null || true; }
trap cleanup EXIT INT TERM

# shellcheck disable=SC2016
cat > "$DRIVER" <<'PYEOF'
"""emit-ab driver — the real logic behind benchmark/emit-ab.sh.

Embedded verbatim into emit-ab.sh (between the __PYDRIVER_PLACEHOLDER__
markers) so the shell wrapper stays a thin dispatcher. Normalization lives
here rather than in sed because it needs to reason about JSON-escaped
absolute paths (every path the emitter writes goes through
serde_json::to_string, which doubles backslashes) and about four
specific structural sites for the pipeline id (never a blind word
replace — pipeline ids are often ordinary English words, e.g. "review",
that also appear constantly in prose).

Modes (argv[1]):
  ab      <templates_dir> <out_dir> <as_placeholder_or_empty>
  variant <id>:<k=v,...>  <ref_template_path> <out_dir>
  diff    <dir_a> <dir_b>

Configuration comes from environment variables set by the shell wrapper:
  HARNESS_AIDP_BIN, HARNESS_SKILL_ROOT, HARNESS_HOME_SKILLS,
  HARNESS_TARGET, HARNESS_FIXTURE.
"""
import difflib
import glob
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile


def _harden_console_encoding():
    # A Windows console's legacy code page (cp1252/cp437) can't represent
    # every byte the aidp binary or a template's own prose emits (em-dashes
    # are all over this repo's YAML). Force UTF-8 with lossy fallback rather
    # than let a diagnostic print crash the run that was reporting a real
    # failure.
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, ValueError):
            pass


def die(msg, code=1):
    sys.stderr.write("emit-ab: " + msg + "\n")
    sys.exit(code)


# ---------------------------------------------------------------------------
# aidp subprocess helpers
# ---------------------------------------------------------------------------

def aidp_env(skill_root):
    e = dict(os.environ)
    e["AIDP_SKILL_ROOT"] = skill_root
    e["AIDP_VAULT"] = "off"
    return e


def run(cmd, env):
    return subprocess.run(
        cmd, env=env, capture_output=True, text=True, encoding="utf-8", errors="replace"
    )


def run_init(aidp_bin, skill_root, pipeline_path, target, inputs_obj, ws):
    cmd = [
        aidp_bin, "run", "init",
        "--pipeline", pipeline_path,
        "--target", target,
        "--inputs", json.dumps(inputs_obj),
        "--workspace-root", ws,
        "--no-vault",
    ]
    r = run(cmd, aidp_env(skill_root))
    if r.returncode != 0:
        die(f"run init failed for {pipeline_path}:\n{r.stderr}")
    run_id = r.stdout.strip()
    if not run_id:
        die(f"run init produced no run id on stdout for {pipeline_path}\nstderr:\n{r.stderr}")
    return run_id


def workflow_emit(aidp_bin, skill_root, run_id, ws, out_path):
    cmd = [aidp_bin, "workflow", "emit", "--run", run_id, "--workspace-root", ws, "--out", out_path]
    r = run(cmd, aidp_env(skill_root))
    if r.returncode != 0:
        die(f"workflow emit failed for run {run_id}:\n{r.stderr}")


def pipeline_show(aidp_bin, skill_root, id_):
    r = run([aidp_bin, "pipeline", "show", id_], aidp_env(skill_root))
    if r.returncode != 0:
        die(f"pipeline show {id_} failed:\n{r.stderr}")
    return json.loads(r.stdout)


def pipeline_list(aidp_bin, skill_root):
    r = run([aidp_bin, "pipeline", "list", "--format", "json-compact"], aidp_env(skill_root))
    if r.returncode != 0:
        die(f"pipeline list failed:\n{r.stderr}")
    return json.loads(r.stdout)


# ---------------------------------------------------------------------------
# Template discovery — mirrors pipeline::discover / pipeline::is_archived:
# every *.yaml under the root save anything below a `legacy/` directory,
# keyed by its top-level `id:` (column 0, so a nested stage's own `id:`-like
# key, always indented, is never mistaken for the pipeline id).
# ---------------------------------------------------------------------------

ID_RE = re.compile(r'^id:\s*"?([^"\s#]+)"?\s*(#.*)?$')


def discover_templates(templates_dir):
    out = {}
    for root, dirs, files in os.walk(templates_dir):
        dirs[:] = [d for d in dirs if d.lower() != "legacy"]
        for fn in files:
            if not fn.endswith(".yaml"):
                continue
            p = os.path.join(root, fn)
            try:
                with open(p, encoding="utf-8") as f:
                    for line in f:
                        m = ID_RE.match(line)
                        if m:
                            out[m.group(1)] = os.path.abspath(p)
                            break
            except OSError:
                continue
    return out


def find_id_in_file(path):
    with open(path, encoding="utf-8") as f:
        for line in f:
            m = ID_RE.match(line)
            if m:
                return m.group(1)
    return None


def load_fixture(path):
    if not os.path.isfile(path):
        die(f"fixture file not found: {path}")
    with open(path, encoding="utf-8") as f:
        try:
            return json.load(f)
        except json.JSONDecodeError as e:
            die(f"fixture file is not valid JSON: {path}: {e}")


# ---------------------------------------------------------------------------
# Normalization
# ---------------------------------------------------------------------------

def prefix_pattern(raw):
    """A regex matching `raw`'s path allowing an arbitrary forward-slash vs
    JSON-escaped-backslash mix at every separator boundary.

    Rust's `PathBuf::join` always inserts a *native* separator regardless of
    what the existing string already ends with, so a single absolute path
    can end up interleaving both style — e.g. on Windows,
    `home.join(".claude/skills")` (see skills::default_search_paths)
    produces `C:\\Users\\me\\.claude/skills`: backslash up to `home`
    (env var content), then the literal "/" baked into the hardcoded
    component string, and it would go back to backslash for any further
    `.join()` call. A plain two-variant (all-"/" / all-"\\\\") substring
    match misses exactly this case, which is why this builds a per-segment
    regex instead: split `raw` on any run of `/`/`\\`, then join the
    (escaped) segments back with an alternation that accepts either a literal
    "/" or the two-byte `\\\\` a single backslash separator becomes once
    serde_json::to_string (aidp's js_str) escapes it — every one of these
    absolute paths is only ever embedded via js_str, never raw."""
    raw = (raw or "").strip()
    if not raw:
        return None
    segments = [s for s in re.split(r"[\\/]+", raw) if s != ""]
    if not segments:
        return None
    sep = r"(?:/|\\\\)"
    return sep.join(re.escape(seg) for seg in segments)


_TAIL_RE_CACHE = {}


def fix_tail_separators(text, token):
    """Right after a placeholder token, the emitter's own `.join()` calls always
    insert a native (backslash, on Windows) separator regardless of which
    slash style the replaced prefix had — so a single absolute path can end up
    mixed (`WS\\.aidp/pipelines\\_no-ticket\\RUNID\\review`). Collapse any
    JSON-escaped-backslash run right after the token to a forward slash;
    leave every other backslash in the file (JSON `\\n`/`\\"` escapes, prose
    mentioning a Windows path) untouched."""
    pat = _TAIL_RE_CACHE.get(token)
    if pat is None:
        pat = re.compile(re.escape(token) + r"((?:\\\\|/|[A-Za-z0-9_.\-])*)")
        _TAIL_RE_CACHE[token] = pat

    def repl(m):
        return token + m.group(1).replace("\\\\", "/")

    return pat.sub(repl, text)


def normalize_pipeline_id(text, pid, placeholder):
    """Replace the pipeline id only at its four structural embedding sites
    (see prompt.rs / workflow_emit.rs::assemble) — never a blind substring
    replace, since a pipeline id is frequently an ordinary English word
    ("review", "audit", "discovery", "study") that also appears throughout
    unrelated prose in the very same file."""
    idr = re.escape(pid)
    text = re.sub(r"aidp-v7-" + idr + r"-RUNID", f"aidp-v7-{placeholder}-RUNID", text)
    text = re.sub(r"— " + idr + r" \(run RUNID\)", f"— {placeholder} (run RUNID)", text)
    text = re.sub(r"`" + idr + r"` \(run `RUNID`\)", f"`{placeholder}` (run `RUNID`)", text)
    text = re.sub(r"stage of pipeline `" + idr + r"`\.", f"stage of pipeline `{placeholder}`.", text)
    return text


def normalize_text(text, run_id, ws, skillroots, pipeline_id=None, placeholder=None):
    if run_id:
        text = text.replace(run_id, "RUNID")
    pat = prefix_pattern(ws)
    if pat:
        text = re.sub(pat, "WS", text)
    for root in skillroots:
        pat = prefix_pattern(root)
        if pat:
            text = re.sub(pat, "SKILLROOT", text)
    text = fix_tail_separators(text, "WS")
    text = fix_tail_separators(text, "SKILLROOT")
    if pipeline_id and placeholder:
        text = normalize_pipeline_id(text, pipeline_id, placeholder)
    return text


# ---------------------------------------------------------------------------
# Manifest
# ---------------------------------------------------------------------------

def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def compute_manifest(aidp_bin, skill_root):
    git_head = ""
    r = subprocess.run(["git", "-C", skill_root, "rev-parse", "HEAD"], capture_output=True, text=True)
    if r.returncode == 0:
        git_head = r.stdout.strip()
    ids = pipeline_list(aidp_bin, skill_root)
    if not ids:
        die("pipeline list returned no templates under AIDP_SKILL_ROOT -- cannot read the settings.emit_effort default")
    probe_id = sorted(x["id"] for x in ids)[0]
    show = pipeline_show(aidp_bin, skill_root, probe_id)
    emit_effort_default = show.get("settings", {}).get("emit_effort")
    return {
        "git_head": git_head,
        "aidp_binary_path": os.path.abspath(aidp_bin),
        "aidp_binary_sha256": sha256_file(aidp_bin),
        "aidp_skill_root": skill_root,
        "settings_emit_effort_default": emit_effort_default,
        "emit_effort_probe_id": probe_id,
    }


def write_manifest(out_dir, aidp_bin, skill_root):
    m = compute_manifest(aidp_bin, skill_root)
    with open(os.path.join(out_dir, "manifest.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(m, f, indent=2, sort_keys=True)
        f.write("\n")
    return m


def load_manifest(d):
    p = os.path.join(d, "manifest.json")
    if not os.path.isfile(p):
        die(f"no manifest.json in {d} -- was it produced by this harness?")
    with open(p, encoding="utf-8") as f:
        return json.load(f)


# ---------------------------------------------------------------------------
# Modes
# ---------------------------------------------------------------------------

def mode_ab(templates_dir, out_dir, as_placeholder):
    aidp_bin = os.environ["HARNESS_AIDP_BIN"]
    skill_root = os.environ["HARNESS_SKILL_ROOT"]
    home_skills = os.environ.get("HARNESS_HOME_SKILLS", "")
    target = os.environ.get("HARNESS_TARGET", "SQIPI-1")
    fixture_path = os.environ["HARNESS_FIXTURE"]

    fixture = load_fixture(fixture_path)
    tpl_map = discover_templates(templates_dir)
    if not tpl_map:
        die(f"no templates discovered under {templates_dir}")

    unresolved_fixture_ids = sorted(set(fixture.keys()) - set(tpl_map.keys()))
    if unresolved_fixture_ids:
        sys.stderr.write(
            "warning: fixture id(s) with no matching template under "
            f"{templates_dir}: {', '.join(unresolved_fixture_ids)}\n"
        )

    ws = os.path.abspath(tempfile.mkdtemp(prefix="aidp-emit-ab-"))
    emitted = 0
    try:
        for id_ in sorted(tpl_map.keys()):
            path = tpl_map[id_]
            inputs_obj = fixture.get(id_, {})
            run_id = run_init(aidp_bin, skill_root, path, target, inputs_obj, ws)
            raw_out = os.path.join(ws, f"{id_}.raw.js")
            workflow_emit(aidp_bin, skill_root, run_id, ws, raw_out)
            with open(raw_out, encoding="utf-8", newline="") as f:
                text = f.read()
            norm = normalize_text(
                text, run_id, ws, [skill_root, home_skills],
                pipeline_id=id_ if as_placeholder else None,
                placeholder=as_placeholder or None,
            )
            with open(os.path.join(out_dir, f"{id_}.norm.js"), "w", encoding="utf-8", newline="\n") as f:
                f.write(norm)
            emitted += 1
            fixture_note = "fixture" if id_ in fixture else "fallback {}"
            sys.stderr.write(f"emitted {id_} (run {run_id}, inputs: {fixture_note})\n")
    finally:
        shutil.rmtree(ws, ignore_errors=True)

    write_manifest(out_dir, aidp_bin, skill_root)
    print(f"wrote {emitted} normalized script(s) + manifest.json to {out_dir}")


def parse_variant_spec(spec):
    if ":" not in spec:
        die(f"--variant needs '<id>:<input>=<value>[,...]', got: {spec}")
    variant_id, overrides_raw = spec.split(":", 1)
    overrides = {}
    overrides_raw = overrides_raw.strip()
    if overrides_raw:
        for pair in overrides_raw.split(","):
            if "=" not in pair:
                die(f"bad --variant override '{pair}' -- expected input=value")
            k, v = pair.split("=", 1)
            try:
                overrides[k] = json.loads(v)
            except json.JSONDecodeError:
                overrides[k] = v
    return variant_id, overrides


def mode_variant(variant_spec, ref_path, out_dir):
    aidp_bin = os.environ["HARNESS_AIDP_BIN"]
    skill_root = os.environ["HARNESS_SKILL_ROOT"]
    home_skills = os.environ.get("HARNESS_HOME_SKILLS", "")
    target = os.environ.get("HARNESS_TARGET", "SQIPI-1")
    fixture_path = os.environ["HARNESS_FIXTURE"]

    variant_id, overrides = parse_variant_spec(variant_spec)

    tpl_map = discover_templates(os.path.join(skill_root, "templates"))
    variant_path = tpl_map.get(variant_id)
    if not variant_path:
        die(f"variant id not found by discovery under {skill_root}/templates: {variant_id}")
    if not os.path.isfile(ref_path):
        die(f"reference template not found: {ref_path}")
    ref_id = find_id_in_file(ref_path) or os.path.splitext(os.path.basename(ref_path))[0]

    fixture = load_fixture(fixture_path)
    variant_inputs = dict(fixture.get(variant_id, {}))
    variant_inputs.update(overrides)
    ref_inputs = dict(fixture.get(ref_id, {}))

    ws = os.path.abspath(tempfile.mkdtemp(prefix="aidp-emit-ab-variant-"))
    results = {}
    try:
        for label, id_, path, inputs_obj in (
            ("reference", ref_id, ref_path, ref_inputs),
            ("variant", variant_id, variant_path, variant_inputs),
        ):
            run_id = run_init(aidp_bin, skill_root, path, target, inputs_obj, ws)
            raw_out = os.path.join(ws, f"{label}.raw.js")
            workflow_emit(aidp_bin, skill_root, run_id, ws, raw_out)
            with open(raw_out, encoding="utf-8", newline="") as f:
                text = f.read()
            norm = normalize_text(text, run_id, ws, [skill_root, home_skills], pipeline_id=id_, placeholder="REF")
            out_name = f"{label}-{id_}.norm.js"
            with open(os.path.join(out_dir, out_name), "w", encoding="utf-8", newline="\n") as f:
                f.write(norm)
            results[label] = (id_, out_name, norm)
            sys.stderr.write(f"emitted {label} ({id_}, run {run_id})\n")
    finally:
        shutil.rmtree(ws, ignore_errors=True)

    write_manifest(out_dir, aidp_bin, skill_root)

    rid, rname, rtext = results["reference"]
    vid, vname, vtext = results["variant"]
    diff_lines = list(difflib.unified_diff(
        rtext.splitlines(), vtext.splitlines(),
        fromfile=f"reference:{rid}", tofile=f"variant:{vid}", lineterm="",
    ))
    diff_path = os.path.join(out_dir, "diff.txt")
    with open(diff_path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(diff_lines) + ("\n" if diff_lines else ""))

    if diff_lines:
        print("\n".join(diff_lines))
        print(f"\n{len([l for l in diff_lines if l[:1] in '+-' and l[:3] not in ('+++', '---')])} changed line(s) -- see {diff_path}")
        sys.exit(1)
    print(f"no differences between reference:{rid} and variant:{vid} after normalization (--as REF)")
    sys.exit(0)


def mode_diff(dir_a, dir_b):
    ma = load_manifest(dir_a)
    mb = load_manifest(dir_b)
    mismatches = []
    if ma.get("aidp_binary_sha256") != mb.get("aidp_binary_sha256"):
        mismatches.append(
            f"aidp_binary_sha256 differs: {ma.get('aidp_binary_sha256')} ({dir_a}) "
            f"vs {mb.get('aidp_binary_sha256')} ({dir_b})"
        )
    if ma.get("aidp_skill_root") != mb.get("aidp_skill_root"):
        mismatches.append(
            f"aidp_skill_root differs: {ma.get('aidp_skill_root')} ({dir_a}) "
            f"vs {mb.get('aidp_skill_root')} ({dir_b})"
        )
    if mismatches:
        die(
            f"refusing to compare {dir_a} and {dir_b} -- manifests disagree:\n  "
            + "\n  ".join(mismatches)
            + "\nAn empty diff taken with two different binaries (or skill roots) proves nothing.",
            code=3,
        )

    files_a = {os.path.basename(p) for p in glob.glob(os.path.join(dir_a, "*.norm.js"))}
    files_b = {os.path.basename(p) for p in glob.glob(os.path.join(dir_b, "*.norm.js"))}
    diffs = []
    for name in sorted(files_a - files_b):
        diffs.append(f"only in {dir_a}: {name}")
    for name in sorted(files_b - files_a):
        diffs.append(f"only in {dir_b}: {name}")
    for name in sorted(files_a & files_b):
        with open(os.path.join(dir_a, name), encoding="utf-8", newline="") as f:
            ta = f.read()
        with open(os.path.join(dir_b, name), encoding="utf-8", newline="") as f:
            tb = f.read()
        if ta != tb:
            diffs.append(f"--- {name} differs ---")
            diffs.extend(difflib.unified_diff(
                ta.splitlines(), tb.splitlines(),
                fromfile=os.path.join(dir_a, name), tofile=os.path.join(dir_b, name), lineterm="",
            ))
    if diffs:
        print("\n".join(diffs))
        sys.exit(1)
    print(f"no differences ({len(files_a & files_b)} normalized script(s) compared, manifests agree)")
    sys.exit(0)


def main():
    _harden_console_encoding()
    if len(sys.argv) < 2:
        die("missing driver mode")
    mode = sys.argv[1]
    if mode == "ab":
        if len(sys.argv) < 4:
            die("ab needs <templates_dir> <out_dir> [as_placeholder]")
        as_placeholder = sys.argv[4] if len(sys.argv) > 4 else ""
        mode_ab(sys.argv[2], sys.argv[3], as_placeholder)
    elif mode == "variant":
        if len(sys.argv) != 5:
            die("variant needs <spec> <ref_path> <out_dir>")
        mode_variant(sys.argv[2], sys.argv[3], sys.argv[4])
    elif mode == "diff":
        if len(sys.argv) != 4:
            die("diff needs <dir_a> <dir_b>")
        mode_diff(sys.argv[2], sys.argv[3])
    else:
        die(f"unknown driver mode: {mode}")


if __name__ == "__main__":
    main()
PYEOF

# ---------------------------------------------------------------------------
# Argument parsing → dispatch to the driver.
# ---------------------------------------------------------------------------

[ $# -ge 1 ] || usage

export HARNESS_AIDP_BIN="$AIDP_BIN_RESOLVED"
export HARNESS_SKILL_ROOT="$SKILL_ROOT"
export HARNESS_HOME_SKILLS="$HOME_SKILLS_DIR"
export HARNESS_TARGET="${HARNESS_TARGET:-SQIPI-1}"
export HARNESS_FIXTURE="${HARNESS_FIXTURE:-$E2E_ROOT/fixtures/template-inputs.json}"
export AIDP_SKILL_ROOT="$SKILL_ROOT"
export AIDP_VAULT=off

case "$1" in
  -h|--help)
    usage
    ;;
  diff)
    [ $# -eq 3 ] || usage
    # Not `exec`: the EXIT trap (cleaning up $DRIVER) only fires on a normal
    # or `set -e`-triggered exit, never past an `exec` that replaces this
    # process image before the trap gets a chance to run.
    "$PY" "$DRIVER" diff "$2" "$3"
    ;;
  --variant)
    [ $# -ge 5 ] || usage
    variant_spec="$2"
    [ "$3" = "--against" ] || usage
    ref_path="$4"
    out_dir="$5"
    [ $# -eq 5 ] || usage
    ref_abs=$(abspath_file "$ref_path") || die "cannot resolve reference template path: $ref_path"
    mkdir -p "$out_dir"
    out_abs=$(abspath_dir "$out_dir") || die "cannot resolve out-dir: $out_dir"
    "$PY" "$DRIVER" variant "$variant_spec" "$ref_abs" "$out_abs"
    ;;
  *)
    [ $# -ge 2 ] && [ $# -le 4 ] || usage
    templates_dir="$1"
    out_dir="$2"
    shift 2
    as_placeholder=""
    while [ $# -gt 0 ]; do
      case "$1" in
        --as) as_placeholder="${2:?--as needs a PLACEHOLDER argument}"; shift 2 ;;
        *) usage ;;
      esac
    done
    [ -d "$templates_dir" ] || die "not a directory: $templates_dir"
    templates_abs=$(abspath_dir "$templates_dir") || die "cannot resolve templates dir: $templates_dir"
    mkdir -p "$out_dir"
    out_abs=$(abspath_dir "$out_dir") || die "cannot resolve out-dir: $out_dir"
    "$PY" "$DRIVER" ab "$templates_abs" "$out_abs" "$as_placeholder"
    ;;
esac
