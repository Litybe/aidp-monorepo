#!/usr/bin/env bash
# setup-gamedev.sh - installation du skill ai-dev-pipeline-v7 pour le profil gamedev (Linux, VPS).
# Équivalent Linux de setup-gamedev.ps1 : mêmes six étapes, mêmes fichiers de config.
#
# Les variables (AIDP_SKILL_ROOT, AIDP_GATEWAY_DIR, PATH) vont dans ~/.aidp/aidp.env, au format
# KEY=VALUE : ~/.bashrc le charge, et le service systemd de la gateway le lit (EnvironmentFile).
# Les fichiers remplacés sont sauvegardés dans ~/.aidp/backup/setup-gamedev/<date>/.
#
# Relançable sans effet de bord. Étapes :
#   1. vérifie les chemins et le binaire aidp déjà installé dans --aidp-bin (rien n'est compilé :
#      src/aidp/bootstrap.sh le fait) ;
#   2. écrit ~/.aidp/aidp.env et le fait charger par ~/.bashrc ;
#   3. ajoute les hooks à ~/.claude/settings.json (fusion idempotente) ;
#   4. écrit ~/.aidp/config.json (vault, CI coupée, worktree_root), les autres clés gardées ;
#   5. avec --project : copie les agents et les commandes du skill dans <projet>/.claude/agents et
#      <projet>/.claude/commands, et y génère les agents aidp-<role>-ro (`aidp setup agents`) ;
#   6. lance `aidp validate --all`, `aidp flow validate` sur chaque flow, puis `aidp doctor`.
#
# Usage : ./setup-gamedev.sh [--vault ~/AIDP/Vault] [--project ~/projects/<jeu>]
#                            [--aidp-bin ~/.aidp/bin] [--worktree-root ~/wt]

set -euo pipefail

vault="$HOME/AIDP/Vault"
project=''
aidp_bin="${AIDP_INSTALL_DIR:-$HOME/.aidp/bin}"
worktree_root="$HOME/wt"

while [ $# -gt 0 ]; do
    case "$1" in
        --vault) vault="$2"; shift 2 ;;
        --project) project="$2"; shift 2 ;;
        --aidp-bin) aidp_bin="$2"; shift 2 ;;
        --worktree-root) worktree_root="$2"; shift 2 ;;
        -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
        *) printf 'Option inconnue : %s (voir --help)\n' "$1" >&2; exit 2 ;;
    esac
done

skill_root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
aidp_home="$HOME/.aidp"
gateway_dir="$aidp_home/gateway"
env_file="$aidp_home/aidp.env"
claude_settings="$HOME/.claude/settings.json"
aidp_config="$aidp_home/config.json"
backup_dir="$aidp_home/backup/setup-gamedev/$(date +%Y%m%d-%H%M%S)"
# Contrôles de `aidp doctor` rouges par construction dans ce profil.
ignored_checks='ci_autopilot_hooks'
read_only_agents='aidp-analyzer-ro.md aidp-planner-ro.md aidp-reviewer-ro.md'

section() { printf '\n=== %s ===\n' "$1"; }
ok()    { printf '  OK    %s\n' "$1"; }
skip()  { printf '  SKIP  %s\n' "$1"; }
warn()  { printf '  WARN  %s\n' "$1"; }
fail()  { printf '  FAIL  %s\n' "$1"; }

full_path() { python3 -c 'import os,sys; print(os.path.abspath(os.path.expanduser(sys.argv[1])))' "$1"; }

backup_file() {
    [ -f "$1" ] || return 0
    mkdir -p "$backup_dir"
    cp -f "$1" "$backup_dir/$2-$(basename "$1")"
}

# Copie quand la cible est absente ou différente ; la cible remplacée est d'abord sauvegardée.
# Code de sortie 0 quand le fichier a été copié.
install_file() {
    mkdir -p "$(dirname "$2")"
    if [ -f "$2" ]; then
        cmp -s "$1" "$2" && return 1
        backup_file "$2" "$3"
    fi
    cp -f "$1" "$2"
}

# 1. Chemins et binaire
section '1/6  Chemins et binaire'
command -v python3 >/dev/null 2>&1 || { fail 'python3 absent (apt install python3).'; exit 1; }
vault="$(full_path "$vault")"
aidp_bin="$(full_path "$aidp_bin")"
worktree_root="$(full_path "$worktree_root")"
if [ -n "$project" ]; then
    project="$(full_path "$project")"
    if [ ! -d "$project" ]; then
        fail "Le projet $project n'existe pas."
        exit 1
    fi
    if [ ! -d "$project/Assets" ] || [ ! -d "$project/ProjectSettings" ]; then
        warn "$project n'a ni Assets/ ni ProjectSettings/ : ce n'est pas un projet Unity, on continue."
    fi
fi
aidp="$aidp_bin/aidp"
if [ ! -x "$aidp" ]; then
    fail "aidp absent de $aidp_bin. Lance src/aidp/bootstrap.sh (il compile et installe aidp), puis relance."
    exit 1
fi
ok "$("$aidp" --version) : $aidp"
ok "skill : $skill_root"
if command -v graphify >/dev/null 2>&1; then
    ok "graphify : $(command -v graphify)"
else
    warn 'graphify absent du PATH : les stages qui lisent le graphe se rabattent sur Grep et Read. Ce script ne l'"'"'installe pas.'
fi

# 2. Variables : ~/.aidp/aidp.env, chargé par ~/.bashrc et par le service systemd
section '2/6  Variables (~/.aidp/aidp.env)'
mkdir -p "$aidp_home" "$gateway_dir"
touch "$env_file"
chmod 600 "$env_file"
set_env() {
    python3 - "$env_file" "$1" "$2" <<'EOF'
import sys
path, name, value = sys.argv[1:4]
lines = open(path, encoding="utf-8").read().splitlines()
entry = f"{name}={value}"
kept = [line for line in lines if not line.startswith(f"{name}=")]
if entry in lines and len(kept) == len(lines) - 1:
    sys.exit(1)
kept.append(entry)
open(path, "w", encoding="utf-8").write("\n".join(kept) + "\n")
EOF
}
for pair in "AIDP_SKILL_ROOT=$skill_root" "AIDP_GATEWAY_DIR=$gateway_dir" "AIDP_INSTALL_DIR=$aidp_bin"; do
    name="${pair%%=*}"
    value="${pair#*=}"
    if set_env "$name" "$value"; then ok "$name = $value"; else skip "$name déjà à $value"; fi
    export "$name=$value"
done
bashrc_line='[ -f "$HOME/.aidp/aidp.env" ] && { set -a; . "$HOME/.aidp/aidp.env"; set +a; }'
if grep -qF "$bashrc_line" "$HOME/.bashrc" 2>/dev/null; then
    skip '~/.bashrc charge déjà ~/.aidp/aidp.env'
else
    printf '\n# aidp (setup-gamedev.sh)\n%s\n' "$bashrc_line" >> "$HOME/.bashrc"
    ok '~/.bashrc charge maintenant ~/.aidp/aidp.env'
fi
path_line="export PATH=\"$aidp_bin:\$PATH\""
if grep -qF "$path_line" "$HOME/.bashrc" 2>/dev/null; then
    skip "$aidp_bin déjà dans le PATH de ~/.bashrc"
else
    printf '%s\n' "$path_line" >> "$HOME/.bashrc"
    ok "$aidp_bin ajouté au PATH (~/.bashrc)"
fi
case ":$PATH:" in *":$aidp_bin:"*) ;; *) export PATH="$aidp_bin:$PATH" ;; esac

# 3. Hooks : aidp calcule la fusion à blanc (--dry-run), ce script l'écrit après sauvegarde.
section '3/6  Hooks Claude Code'
merge_json="$("$aidp" setup merge-hooks --example "$skill_root/hooks/settings.example.json" \
    --target "$claude_settings" --dry-run)" || { fail 'aidp setup merge-hooks --dry-run a échoué'; exit 1; }
hooks_added="$(printf '%s' "$merge_json" | python3 -c 'import json,sys; print(json.load(sys.stdin)["hooks_added"])')"
if [ "$hooks_added" = "0" ]; then
    skip "hooks aidp déjà présents dans $claude_settings"
else
    backup_file "$claude_settings" claude
    mkdir -p "$(dirname "$claude_settings")"
    printf '%s' "$merge_json" | python3 -c '
import json, sys
preview = json.load(sys.stdin)["preview"]
open(sys.argv[1], "w", encoding="utf-8").write(json.dumps(preview, indent=2, ensure_ascii=False) + "\n")
' "$claude_settings"
    ok "$hooks_added hook(s) aidp ajouté(s) à $claude_settings"
fi

# 4. Config aidp : vault, CI coupée, worktree_root ; les autres clés gardées
section '4/6  Config aidp'
mkdir -p "$vault" "$worktree_root"
config_state="$(python3 - "$aidp_config" "$vault" "$worktree_root" <<'EOF'
import json, os, sys
path, vault, worktree_root = sys.argv[1:4]
config = {}
if os.path.exists(path):
    config = json.load(open(path, encoding="utf-8"))
ci = config.get("ci") or {}
if config.get("vault") == vault and ci.get("enabled") is False and config.get("worktree_root") == worktree_root:
    print("unchanged")
else:
    print("changed")
EOF
)"
if [ "$config_state" = "unchanged" ]; then
    skip "$aidp_config déjà à jour : vault $vault, CI coupée, worktrees $worktree_root"
else
    backup_file "$aidp_config" aidp
    python3 - "$aidp_config" "$vault" "$worktree_root" <<'EOF'
import json, os, sys
path, vault, worktree_root = sys.argv[1:4]
config = {}
if os.path.exists(path):
    config = json.load(open(path, encoding="utf-8"))
config["vault"] = vault
config["worktree_root"] = worktree_root
ci = config.get("ci") or {}
ci["enabled"] = False
config["ci"] = ci
os.makedirs(os.path.dirname(path), exist_ok=True)
open(path, "w", encoding="utf-8").write(json.dumps(config, indent=2, ensure_ascii=False) + "\n")
EOF
    ok "$aidp_config : vault $vault, CI coupée, worktrees $worktree_root"
fi

# 5. Agents et commandes, dans le projet seulement
section '5/6  Agents et commandes du projet'
if [ -z "$project" ]; then
    skip "pas de --project : agents et commandes non installés (~/.claude n'est jamais touché)"
else
    agents_dir="$project/.claude/agents"
    commands_dir="$project/.claude/commands"
    changed=0
    agent_count=0
    for agent in "$skill_root"/agents/*.md; do
        agent_count=$((agent_count + 1))
        if install_file "$agent" "$agents_dir/$(basename "$agent")" agents; then changed=$((changed + 1)); fi
    done
    ok "$agent_count agent(s) dans $agents_dir"
    command_count=0
    for command_file in "$skill_root"/commands/*.md; do
        command_count=$((command_count + 1))
        if install_file "$command_file" "$commands_dir/$(basename "$command_file")" commands; then changed=$((changed + 1)); fi
    done
    ok "$command_count commande(s) dans $commands_dir"
    for name in $read_only_agents; do backup_file "$agents_dir/$name" agents; done
    # `aidp setup agents` lit les personas sources dans ~/.claude/agents : on lui donne un HOME
    # temporaire qui pointe vers les agents du projet, pour ne jamais toucher ~/.claude/agents.
    persona_home="$(mktemp -d)"
    mkdir -p "$persona_home/.claude"
    ln -s "$agents_dir" "$persona_home/.claude/agents"
    if ! HOME="$persona_home" "$aidp" setup agents --dest "$agents_dir" --force --no-vault >/dev/null; then
        rm -rf "$persona_home"
        fail 'aidp setup agents a échoué'
        exit 1
    fi
    rm -rf "$persona_home"
    ok "agents aidp-<role>-ro générés dans $agents_dir"
    if [ "$changed" -gt 0 ]; then
        ok "$changed fichier(s) copié(s) ; les versions remplacées sont dans $backup_dir"
    fi
fi

# 6. Validation et doctor
section '6/6  Validation et doctor'
# Seuls des providers pas encore déclarés (hermes-* avant la configuration de Hermes) : WARN.
only_missing_providers() {
    printf '%s\n' "$1" | grep -v -e '^Error: ' -e '^$' | grep -qv 'unknown provider' && return 1
    printf '%s' "$1" | grep -q 'unknown provider'
}
missing_providers=0
if validate_output="$("$aidp" validate --all 2>&1)"; then
    ok 'aidp validate --all : tous les templates sont valides'
elif only_missing_providers "$validate_output"; then
    missing_providers=1
    warn "providers absents de $aidp_config : $(printf '%s' "$validate_output" | grep -o 'unknown provider `[^`]*`' | sort -u | tr '\n' ' ')"
    warn 'déclare-les (skill/hermes/README.md, examples/aidp-config.hermes.example.json), puis relance ce script'
else
    printf '%s\n' "$validate_output"
    fail 'aidp validate --all a échoué (détail ci-dessus)'
    exit 1
fi
flow_names=''
for flow in "$skill_root"/templates/flows/*.yaml; do
    if ! flow_output="$("$aidp" flow validate "$flow" 2>&1)"; then
        if [ "$missing_providers" -eq 1 ] && only_missing_providers "$flow_output"; then
            continue
        fi
        printf '%s\n' "$flow_output"
        fail "flow $(basename "$flow") invalide (détail ci-dessus)"
        exit 1
    fi
    flow_names="$flow_names $(basename "$flow" .yaml)"
done
ok "flows valides :$flow_names"
doctor_args=(doctor --format json-compact)
if [ -n "$project" ]; then doctor_args+=(--workspace-root "$project"); fi
doctor_json="$("$aidp" "${doctor_args[@]}" || true)"
failed_count="$(printf '%s' "$doctor_json" | python3 -c '
import json, sys
ignored = set(sys.argv[1].split())
failed = 0
for check in json.load(sys.stdin)["checks"]:
    name, detail, fix = check["name"], check.get("detail", ""), check.get("fix")
    if check["ok"]:
        print("  OK    %s: %s" % (name, detail), file=sys.stderr)
    elif name in ignored:
        print("  SKIP  %s : attendu dans le profil gamedev (pas de CI)" % name, file=sys.stderr)
    else:
        failed += 1
        print("  FAIL  %s: %s%s" % (name, detail, " -> %s" % fix if fix else ""), file=sys.stderr)
print(failed)
' "$ignored_checks")"

printf '\n'
if [ "$failed_count" = "0" ] && [ "$missing_providers" -eq 0 ]; then
    printf 'Setup gamedev terminé. Ouvre un nouveau terminal (source ~/.bashrc) ou une nouvelle session,\n'
    printf 'puis redémarre la gateway : systemctl --user restart aidp-gateway\n'
    exit 0
fi
printf 'Setup gamedev terminé avec %s contrôle(s) en échec et des providers à déclarer, listés ci-dessus.\n' "$failed_count"
printf 'Ouvre un nouveau terminal, corrige-les, puis relance ce script.\n'
exit 1
