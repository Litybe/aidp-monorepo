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

Workflow GitHub `android` (`.github/workflows/android.yml`) : lancé au merge sur `main` d'une PR qui
modifie `src/aidp-android/**`. L'artefact `aidp-debug-apk` contient un APK debug (aarch64),
signé avec `debug.keystore` (versionné, même clé à chaque build : un nouvel APK s'installe par-dessus
l'ancien sans perdre l'adresse ni le jeton), HTTP en clair autorisé. Mise à jour manuelle : télécharger
l'artefact et installer l'APK.

## Build local

Prérequis : Node, JDK 17, Android SDK + NDK (`ANDROID_HOME`, `NDK_HOME`), Rust avec la cible `aarch64-linux-android`.

```bash
cd src/aidp-studio && npm ci && cd ../aidp-android
npm ci
npm run tauri -- icon src-tauri/icons/icon.png
npm run tauri -- android init
npm run tauri -- android build --debug --apk --target aarch64
```

`src-tauri/gen/` est généré (non versionné).
