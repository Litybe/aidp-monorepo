# aidp sur un VPS Linux

Faire tourner aidp (gateway, sessions, tickets, Kanban, flows, mémoire), les agents Hermes et
l'éditeur Unity sur un VPS toujours allumé. Le desk (PC) et l'app Android s'y connectent à distance.

Hors périmètre sur le VPS : le desk, Studio en local, le launcher et `flow unity-focus`.
Les scénarios PlayMode (flow `game-test-code`) ne se jouent pas sur le VPS, il faut les lancer depuis le PC.
Les suites EditMode et PlayMode, elles, tournent toujours dans GitHub Actions (`unity-tests.yml`).

## Machine

- Ubuntu 24.04, **x86_64 obligatoire** (pas d'éditeur Unity sur ARM).
- 8 vCPU et 16 Go de RAM au minimum, 150 Go de disque. Le script ajoute 8 Go de swap.
- Pas de GPU : l'éditeur s'affiche sur un écran virtuel `:99` (Xvfb) avec le rendu OpenGL logiciel de Mesa.

## Installation

```sh
git clone <monorepo> ~/AIDP
git clone <projet du jeu> ~/projects/<jeu>
~/AIDP/src/aidp/scripts/vps/install-vps.sh --project ~/projects/<jeu>
```

Le script est relançable. Il installe les paquets (outils de compilation, Python, Xvfb, openbox,
x11vnc, Mesa, ffmpeg, gh, Unity Hub, Tailscale) et Rust. Il installe aussi aidp (`bootstrap.sh`),
le skill (`skill/setup-gamedev.sh`), l'éditeur Unity de la version du projet et les services systemd.

| Fichier | Rôle |
|---|---|
| `install-vps.sh` | Installation complète du VPS |
| `systemd/aidp-gateway.service` | Gateway aidp sur `127.0.0.1:3001`, redémarrée si elle plante |
| `systemd/unity-xvfb.service` | Écran virtuel `:99` et gestionnaire de fenêtres openbox |
| `systemd/unity-editor.service` | Éditeur Unity ouvert en permanence sur le projet |
| `systemd/unity-vnc.service` | VNC à la demande sur `:99`, lié à `127.0.0.1` |
| `../../../../skill/setup-gamedev.sh` | Équivalent Linux de `setup-gamedev.ps1` |

Toutes les variables sont dans `~/.aidp/aidp.env` : `AIDP_SKILL_ROOT`, `AIDP_GATEWAY_DIR`,
`AIDP_UI_TOKEN`, `UNITY_EDITOR`, `UNITY_PROJECT` et `AIDP_GUARD_*`. Ce fichier est chargé par
`~/.bashrc` et par les services. Après une modification, lance `systemctl --user restart aidp-gateway`.

## Étapes manuelles (une seule fois)

1. **Tailscale.** Lance `sudo tailscale up`, puis `tailscale serve --bg 3001`. La gateway est alors
   publiée en HTTPS sur `https://<vps>.<tailnet>.ts.net`, dans ton réseau privé seulement. Le port 3001
   n'est jamais ouvert sur Internet. Voir aussi `docs/phone-https.md`.
2. **Desk et Android.** Le desk lit `aidp-desk.json` : `{"url": "https://<vps>.<tailnet>.ts.net", "token": "<jeton>"}`.
   L'app Android demande la même adresse et le même jeton au premier lancement.
   Pour afficher le jeton : `grep AIDP_UI_TOKEN ~/.aidp/aidp.env`. Si une requête est refusée
   pour cause d'origine, ajoute l'origine à `AIDP_ALLOWED_ORIGINS` dans `~/.aidp/aidp.env`.
3. **GitHub.** Lance `gh auth login`, puis `gh auth setup-git`.
4. **Hermes Agent.** Installe-le en suivant sa documentation officielle, puis connecte tes abonnements.
   Vérifie d'abord que ta version de Hermes accepte bien tes abonnements Claude et Antigravity.
   Crée ensuite les profils `aidp-*` et les entrées `hermes-*` de `~/.aidp/config.json`
   (`skill/hermes/README.md`, section « Linux (VPS) »).
5. **Licence Unity Personal.**
   ```sh
   x11vnc -storepasswd ~/.vnc/passwd
   systemctl --user start unity-vnc
   ```
   Depuis le PC : `ssh -L 5900:127.0.0.1:5900 <vps>`, puis ouvre un client VNC sur `localhost:5900`.
   Sur le VPS : `DISPLAY=:99 unityhub &`. Connecte-toi et ajoute une licence Personal.
   Si l'installation headless de l'éditeur a échoué, installe la version du projet depuis Unity Hub.
6. **Éditeur.** Lance `systemctl --user start unity-editor`, puis `systemctl --user stop unity-vnc`.
7. **Relance `skill/setup-gamedev.sh --project <jeu>`.** Au premier passage, le script signale les providers
   `hermes-*` pas encore déclarés : ils le sont à l'étape 4. `aidp doctor` signale aussi trois contrôles rouges
   sur une machine neuve :
   - `agents` et `agent_toolsets` lisent `~/.claude/agents`, qui est vide. Les agents sont dans
     `<jeu>/.claude/agents`. Copie-les dans `~/.claude/agents` si tu veux que ces deux contrôles passent au vert.
   - `providers: claude` signale que le binaire `claude` est introuvable. Installe Claude Code
     (`npm i -g @anthropic-ai/claude-code`), ou retire le provider `claude` de `~/.aidp/config.json` et
     des règles de routage si tu n'utilises que Hermes.

## Exploitation

| Besoin | Commande |
|---|---|
| État des services | `systemctl --user status aidp-gateway unity-editor` |
| Journaux de la gateway | `journalctl --user -u aidp-gateway -f` |
| Console Unity | `tail -f ~/.config/unity3d/Editor.log` |
| Voir l'éditeur | `systemctl --user start unity-vnc` et le tunnel SSH ci-dessus |
| Mettre à jour aidp | `cd ~/AIDP && git pull --ff-only && src/aidp/bootstrap.sh && systemctl --user restart aidp-gateway` |
| Diagnostic | `aidp doctor` |

Une compilation Rust en parallèle avec Unity charge fortement 8 vCPU partagés. Évite de lancer
`bootstrap.sh` pendant un flow Unity.
