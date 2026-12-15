#!/usr/bin/env bash
# install-vps.sh - prépare un VPS Ubuntu 24.04 (x86_64) pour aidp, Hermes et Unity.
# À lancer en utilisateur normal avec sudo (pas en root), depuis le clone du monorepo :
#   git clone <monorepo> ~/AIDP && ~/AIDP/src/aidp/scripts/vps/install-vps.sh --project ~/projects/<jeu>
#
# Étapes (relançables sans effet de bord) :
#   1. vérifications (Ubuntu, x86_64, sudo) et swap de 8 Go s'il n'y en a pas ;
#   2. paquets système : compilation, Python, Xvfb + openbox + x11vnc, Mesa, ffmpeg, gh, Unity Hub,
#      Tailscale ;
#   3. Rust (rustup), puis aidp (src/aidp/bootstrap.sh) et le skill (skill/setup-gamedev.sh) ;
#   4. éditeur Unity de la version du projet (ProjectSettings/ProjectVersion.txt), via Unity Hub ;
#   5. ~/.aidp/aidp.env (UNITY_EDITOR, UNITY_PROJECT, AIDP_UI_TOKEN) et services systemd utilisateur.
# Ce qu'il reste à faire à la main (connexions, licence Unity, Hermes) est affiché à la fin et
# détaillé dans scripts/vps/README.md.
#
# Options : --project <dossier du projet Unity> (requis sauf avec --skip-unity)
#           --vault <dossier> (défaut ~/AIDP/Vault)   --worktree-root <dossier> (défaut ~/wt)
#           --swap-gb <n> (défaut 8, 0 pour ne pas en créer)   --skip-unity

set -euo pipefail

project=''
vault="$HOME/AIDP/Vault"
worktree_root="$HOME/wt"
swap_gb=8
skip_unity=0

while [ $# -gt 0 ]; do
    case "$1" in
        --project) project="$2"; shift 2 ;;
        --vault) vault="$2"; shift 2 ;;
        --worktree-root) worktree_root="$2"; shift 2 ;;
        --swap-gb) swap_gb="$2"; shift 2 ;;
        --skip-unity) skip_unity=1; shift ;;
        -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
        *) printf 'Option inconnue : %s (voir --help)\n' "$1" >&2; exit 2 ;;
    esac
done

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
aidp_src="$(cd "$script_dir/../.." && pwd)"
monorepo="$(cd "$aidp_src/../.." && pwd)"
skill_root="$monorepo/skill"
env_file="$HOME/.aidp/aidp.env"
unit_dir="$HOME/.config/systemd/user"

section() { printf '\n=== %s ===\n' "$1"; }
ok()    { printf '  OK    %s\n' "$1"; }
skip()  { printf '  SKIP  %s\n' "$1"; }
warn()  { printf '  WARN  %s\n' "$1"; }
fail()  { printf '  FAIL  %s\n' "$1"; }

# Pose NAME=VALUE dans ~/.aidp/aidp.env (remplace une valeur existante).
set_env() {
    mkdir -p "$(dirname "$env_file")"
    touch "$env_file"
    chmod 600 "$env_file"
    python3 - "$env_file" "$1" "$2" <<'EOF'
import sys
path, name, value = sys.argv[1:4]
lines = [line for line in open(path, encoding="utf-8").read().splitlines() if not line.startswith(f"{name}=")]
lines.append(f"{name}={value}")
open(path, "w", encoding="utf-8").write("\n".join(lines) + "\n")
EOF
}

env_value() { sed -n "s/^$1=//p" "$env_file" 2>/dev/null | tail -n 1; }

# 1. Vérifications et swap
section '1/5  Vérifications et swap'
if [ "$(id -u)" -eq 0 ]; then
    fail "Lance ce script avec ton utilisateur (il appelle sudo lui-même), pas en root."
    exit 1
fi
if [ "$(uname -m)" != "x86_64" ]; then
    fail "Processeur $(uname -m) : l'éditeur Unity Linux n'existe qu'en x86_64."
    exit 1
fi
. /etc/os-release
if [ "${ID:-}" != "ubuntu" ]; then
    warn "Système ${PRETTY_NAME:-inconnu} : ce script vise Ubuntu 24.04, on continue."
else
    ok "$PRETTY_NAME, $(nproc) vCPU, $(free -g | awk '/^Mem:/ {print $2}') Go de RAM"
fi
if [ "$skip_unity" -eq 0 ]; then
    if [ -z "$project" ]; then
        fail "--project manquant : donne le dossier du projet Unity (ou --skip-unity)."
        exit 1
    fi
    project="$(cd "$project" && pwd)"
    if [ ! -f "$project/ProjectSettings/ProjectVersion.txt" ]; then
        fail "$project/ProjectSettings/ProjectVersion.txt absent : ce n'est pas un projet Unity."
        exit 1
    fi
fi
sudo -v
if [ "$swap_gb" -gt 0 ] && [ "$(swapon --show --noheadings | wc -l)" -eq 0 ]; then
    sudo fallocate -l "${swap_gb}G" /swapfile
    sudo chmod 600 /swapfile
    sudo mkswap /swapfile >/dev/null
    sudo swapon /swapfile
    grep -q '^/swapfile ' /etc/fstab || echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab >/dev/null
    ok "swap de ${swap_gb} Go créé (/swapfile)"
else
    skip 'swap déjà présent (ou --swap-gb 0)'
fi

# 2. Paquets système
section '2/5  Paquets système'
sudo apt-get update -qq
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
    build-essential pkg-config libssl-dev git curl wget gpg ca-certificates unzip jq ripgrep openssl \
    python3 python3-venv python3-pip pipx \
    xvfb xauth openbox x11vnc mesa-utils libgl1-mesa-dri libglu1-mesa \
    libxcursor1 libxrandr2 libxinerama1 libxi6 libnss3 libgbm1 libsecret-1-0 ffmpeg >/dev/null
# Paquets renommés entre les versions d'Ubuntu (suffixe t64 depuis la 24.04).
for candidates in 'libasound2t64 libasound2' 'libgtk-3-0t64 libgtk-3-0'; do
    for package in $candidates; do
        if sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "$package" >/dev/null 2>&1; then break; fi
    done
done
ok 'outils de compilation, Python, Xvfb, openbox, x11vnc, Mesa, ffmpeg'

if command -v gh >/dev/null 2>&1; then
    skip "gh déjà installé ($(gh --version | head -n 1))"
else
    sudo mkdir -p -m 755 /etc/apt/keyrings
    wget -qO- https://cli.github.com/packages/githubcli-archive-keyring.gpg \
        | sudo tee /etc/apt/keyrings/githubcli-archive-keyring.gpg >/dev/null
    sudo chmod go+r /etc/apt/keyrings/githubcli-archive-keyring.gpg
    echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/githubcli-archive-keyring.gpg] https://cli.github.com/packages stable main" \
        | sudo tee /etc/apt/sources.list.d/github-cli.list >/dev/null
    sudo apt-get update -qq && sudo apt-get install -y -qq gh >/dev/null
    ok 'gh installé'
fi

if [ "$skip_unity" -eq 1 ]; then
    skip 'Unity Hub (--skip-unity)'
elif command -v unityhub >/dev/null 2>&1; then
    skip 'Unity Hub déjà installé'
else
    wget -qO- https://hub.unity3d.com/linux/keys/public \
        | gpg --dearmor | sudo tee /usr/share/keyrings/Unity_Technologies_ApS.gpg >/dev/null
    echo 'deb [signed-by=/usr/share/keyrings/Unity_Technologies_ApS.gpg] https://hub.unity3d.com/linux/repos/deb stable main' \
        | sudo tee /etc/apt/sources.list.d/unityhub.list >/dev/null
    sudo apt-get update -qq && sudo apt-get install -y -qq unityhub >/dev/null
    ok 'Unity Hub installé'
fi

if command -v tailscale >/dev/null 2>&1; then
    skip 'Tailscale déjà installé'
else
    curl -fsSL https://tailscale.com/install.sh | sh >/dev/null
    ok 'Tailscale installé'
fi

# 3. Rust, aidp et skill
section '3/5  Rust, aidp et skill'
if ! command -v cargo >/dev/null 2>&1 && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null
    ok 'rustup installé'
fi
export PATH="$HOME/.cargo/bin:$PATH"
"$aidp_src/bootstrap.sh"
setup_args=(--vault "$vault" --worktree-root "$worktree_root")
if [ -n "$project" ]; then setup_args+=(--project "$project"); fi
"$skill_root/setup-gamedev.sh" "${setup_args[@]}" || warn 'setup-gamedev.sh signale des contrôles en échec (voir ci-dessus) : on continue.'

# 4. Éditeur Unity de la version du projet
section '4/5  Éditeur Unity'
if [ "$skip_unity" -eq 1 ]; then
    skip 'éditeur Unity (--skip-unity)'
else
    version_line="$(sed -n 's/^m_EditorVersionWithRevision: //p' "$project/ProjectSettings/ProjectVersion.txt")"
    unity_version="${version_line%% *}"
    unity_changeset="$(printf '%s' "$version_line" | sed -n 's/.*(\(.*\)).*/\1/p')"
    unity_editor="$HOME/Unity/Hub/Editor/$unity_version/Editor/Unity"
    if [ -x "$unity_editor" ]; then
        skip "Unity $unity_version déjà installé : $unity_editor"
    else
        printf '  ...   installation de Unity %s (%s), plusieurs Go à télécharger\n' "$unity_version" "$unity_changeset"
        xvfb-run -a unityhub --headless install-path --set "$HOME/Unity/Hub/Editor" >/dev/null 2>&1 || true
        if xvfb-run -a unityhub --headless install --version "$unity_version" --changeset "$unity_changeset"; then
            ok "Unity $unity_version installé"
        else
            warn "L'installation headless a échoué : installe Unity $unity_version depuis Unity Hub par VNC (README)."
        fi
    fi
    set_env UNITY_EDITOR "$unity_editor"
    set_env UNITY_PROJECT "$project"
    set_env AIDP_UNITY_EDITOR_LOG "$HOME/.config/unity3d/Editor.log"
    set_env AIDP_GUARD_EDITOR_ROOT "$project"
    ok "UNITY_EDITOR et UNITY_PROJECT dans $env_file"
fi
vault="$(cd "$vault" && pwd)"
worktree_root="$(cd "$worktree_root" && pwd)"
set_env AIDP_GUARD_VAULT "$vault"
set_env AIDP_GUARD_WORKTREE_ROOT "$worktree_root"
ok 'racines du garde-fou Hermes (AIDP_GUARD_*) dans le fichier d'"'"'environnement'

# 5. Jeton de la gateway et services systemd
section '5/5  Services systemd'
if [ -z "$(env_value AIDP_UI_TOKEN)" ]; then
    set_env AIDP_UI_TOKEN "$(openssl rand -hex 24)"
    ok "AIDP_UI_TOKEN généré dans $env_file"
else
    skip 'AIDP_UI_TOKEN déjà présent'
fi
mkdir -p "$unit_dir" "$HOME/.vnc"
units='aidp-gateway.service unity-xvfb.service unity-editor.service unity-vnc.service'
for unit in $units; do
    cp -f "$script_dir/systemd/$unit" "$unit_dir/$unit"
done
ok "unités copiées dans $unit_dir"
sudo loginctl enable-linger "$USER"
ok "linger activé : les services tournent sans session ouverte"
systemctl --user daemon-reload
systemctl --user enable --now aidp-gateway.service >/dev/null
ok 'aidp-gateway démarré (127.0.0.1:3001)'
if [ "$skip_unity" -eq 0 ]; then
    systemctl --user enable --now unity-xvfb.service >/dev/null
    ok 'écran virtuel :99 démarré'
    systemctl --user enable unity-editor.service >/dev/null
    ok "unity-editor activé ; démarre-le après l'activation de la licence (voir ci-dessous)"
fi

cat <<EOF

Installation terminée. À faire une seule fois, à la main (détails : src/aidp/scripts/vps/README.md) :
  1. Tailscale : sudo tailscale up, puis tailscale serve --bg 3001
     Desk : aidp-desk.json {"url": "https://<vps>.<tailnet>.ts.net", "token": "<AIDP_UI_TOKEN>"}
     Android : même adresse et même jeton. Le jeton : grep AIDP_UI_TOKEN $env_file
  2. GitHub : gh auth login, puis gh auth setup-git
  3. Hermes Agent : installe-le (doc officielle), connecte tes abonnements, puis crée les profils
     aidp-* (skill/hermes/README.md, section Linux)
EOF
if [ "$skip_unity" -eq 0 ]; then
    cat <<EOF
  4. Licence Unity : x11vnc -storepasswd ~/.vnc/passwd, systemctl --user start unity-vnc,
     tunnel ssh -L 5900:127.0.0.1:5900 <vps>, client VNC sur localhost:5900,
     puis dans un terminal : DISPLAY=:99 unityhub  (connexion, licence Personal)
  5. systemctl --user start unity-editor, puis systemctl --user stop unity-vnc
EOF
fi
