# aidp-android

Coquille Tauri 2 minimale : l'APK embarque le front `src/aidp-studio` (build `--mode android`) et parle
au daemon aidp sur le LAN en HTTP avec le jeton Bearer. Aucune commande Rust, aucun plugin.

## Côté daemon

```powershell
$env:AIDP_UI_TOKEN = "<jeton d'au moins 16 caractères>"
$env:AIDP_ALLOWED_ORIGINS = "http://tauri.localhost"   # origine de la WebView Android
aidp gateway serve --bind 0.0.0.0                       # écoute sur le LAN (le jeton est alors obligatoire)
```

Au premier lancement, l'app demande l'adresse du daemon (ex. `http://192.168.1.10:3001`) et le jeton.

## Récupérer l'APK

Workflow GitHub `android` (`.github/workflows/android.yml`) : lancement manuel ou push sur
`src/aidp-android/**`, `src/aidp-studio/**`. L'artefact `aidp-debug-apk` contient un APK debug (aarch64),
signé avec la clé debug donc installable, HTTP en clair autorisé.

## Build local

Prérequis : Node, JDK 17, Android SDK + NDK (`ANDROID_HOME`, `NDK_HOME`), Rust avec la cible `aarch64-linux-android`.

```bash
cd src/aidp-studio && npm ci && cd ../aidp-android
npx @tauri-apps/cli icon src-tauri/icons/icon.png
npx @tauri-apps/cli android init
npx @tauri-apps/cli android build --debug --apk --target aarch64
```

`src-tauri/gen/` est généré (non versionné).
