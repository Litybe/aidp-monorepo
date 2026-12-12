# aidp-desk-web (spike)

AIDP Desk en Tauri v2 : coquille desktop qui charge le build React de `aidp-studio` (mode Vite `desk`). Rust garde le natif ; `src/aidp-desk` (egui) reste intact.

- Commande Tauri `desk_info` -> `{ version, daemonUrl }`. `daemonUrl` lu dans `aidp-desk.json` (clé `url`, dossier `$AIDP_DESK_DIR` sinon à côté de l'exe), défaut `http://127.0.0.1:3001`.
- Studio en mode `desk` appelle `desk_info` au démarrage (`window.__TAURI__`, sans `@tauri-apps/api`) et parle au daemon à cette URL. Pas d'écran de saisie serveur.
- CORS : l'origine WebView2 est `http://tauri.localhost`. À ajouter dans `~/.aidp/config.json` -> `daemon.allowed_origins` (ou env `AIDP_ALLOWED_ORIGINS`) si absente.

## Dev

    cd src/aidp-desk-web && npm install && npm run tauri dev

(Vite Studio sur 127.0.0.1:5183.) Sans CLI : `cargo build` dans `src-tauri` suffit à compiler le binaire.

## Build

    npm run tauri build

Ou `npm --prefix ../aidp-studio run build -- --mode desk` puis `cargo build --release` dans `src-tauri`.

## Statut

Spike : auth Bearer, terminal/PTY natif, tray et mises à jour non portés.
