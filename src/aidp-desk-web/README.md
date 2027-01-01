# aidp-desk-web

AIDP Desk : coquille desktop Tauri v2 (binaire `aidp-desk.exe`) qui embarque le build React de `aidp-studio` (mode Vite `desk`). Rust garde le natif ; la logique métier reste dans le daemon.

## Architecture

- `src-tauri/src/main.rs` : fenêtre, plugins (dialog, opener, window-state, single-instance), commandes `desk_info` et `open_window`.
- `src-tauri/src/term/` : terminaux natifs (PTY local, distant), commandes `term_*`.
- Studio en mode `desk` (`IS_DESK`) appelle les commandes via `window.__TAURI__` (sans `@tauri-apps/api`).
- `desk_info` -> `{ version, daemonUrl, token }`, lu dans `aidp-desk.json` (clés `url`, `token` ; dossier `$AIDP_DESK_DIR`, sinon à côté de l'exe). Défaut : `http://127.0.0.1:3001`. Le `token`, s'il est présent, sert de Bearer. Le fichier est lu une fois, au démarrage ; un fichier illisible ou invalide est signalé par une boîte de dialogue.
- Fenêtre : au démarrage, sonde `<url>/api/health` (≤ 2 s, `--url` sinon `aidp-desk.json`) ; si le daemon répond, la fenêtre charge l'UI qu'il sert (IPC Tauri autorisée par `capabilities/default.json` `remote.urls`, loopback seulement), sinon le build embarqué (`dist-desk`).
- CORS : l'origine WebView2 est `http://tauri.localhost`. À ajouter dans `~/.aidp/config.json` -> `daemon.allowed_origins` (ou env `AIDP_ALLOWED_ORIGINS`) si absente.

## Desk lancé depuis Claude Code

Un Desk lancé depuis une session Claude Code hérite de ses variables de connexion (`CLAUDECODE`,
`CLAUDE_CODE_ENTRYPOINT`, `CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH`, `CLAUDE_CODE_OAUTH_TOKEN`...), qui priment sur
l'endpoint et le token d'un provider. Chaque terminal du Desk les vide (`HOST_AUTH_ENV`, `src-tauri/src/term/child_env.rs`).
Vérifier le compte utilisé avec `/status`.

## Dev

    cd src/aidp-desk-web && npm install && npm run tauri dev

(Vite Studio sur 127.0.0.1:5183.) Sans CLI : `cargo build` dans `src-tauri` suffit à compiler le binaire.

## Build

    npm --prefix ../aidp-studio run build -- --mode desk --outDir dist-desk
    cd src-tauri && cargo build --release --features custom-protocol

Résultat : `src-tauri/target/release/aidp-desk.exe`. Le launcher (`src/aidp-launcher`) enchaîne ces deux étapes (plus `npm ci` si `node_modules` manque) et installe l'exe dans `bin_dir`.

## Limites

Tray et mises à jour automatiques non portés.
