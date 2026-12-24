# aidp-android

Coquille Tauri 2 minimale : l'APK embarque le front `src/aidp-studio` (build `--mode android`) et parle
au daemon aidp sur le LAN en HTTP avec le jeton Bearer. Aucune commande Rust, aucun plugin.

## Côté daemon

`start-daemon.ps1` (sans `-LocalOnly`) fait le nécessaire : écoute LAN, jeton dans
`gateway\ui-token.txt`, et `AIDP_ALLOWED_ORIGINS=http://tauri.localhost` (origine de la WebView Android)
si la variable n'est pas déjà définie. À la main :

```powershell
$env:AIDP_UI_TOKEN = "<jeton d'au moins 32 caractères>"
$env:AIDP_ALLOWED_ORIGINS = "http://tauri.localhost"
aidp gateway serve --bind 0.0.0.0
```

Sans cette origine, l'app affiche « Daemon injoignable » alors que le daemon répond.

Au premier lancement, l'app demande l'adresse du daemon (ex. `http://192.168.1.10:3001`) et le jeton.
À partir d'Android 17, elle demande aussi l'accès au réseau local : sans lui, le daemon reste injoignable.

## Dictée vocale

Le bouton micro envoie l'audio à Gemini quand le daemon a une clé (`~/.aidp/gemini-key.txt` sur le PC) ; le
téléphone doit avoir accès à Internet. Sinon, il utilise le `SpeechRecognizer` natif d'Android (pont JS
`AidpSpeech` dans `MainActivity.kt`). La permission micro est demandée au premier usage.
Pour ce secours, il faut un service de reconnaissance vocale sur le téléphone (ex. Google).

## Récupérer l'APK

Workflow GitHub `android` (`.github/workflows/android.yml`) : lancé au merge sur `main` d'une PR qui
modifie `src/aidp-android/**` ou `src/aidp-studio/**` (le front est embarqué dans l'APK). L'artefact `aidp-debug-apk` contient un APK debug (aarch64),
signé avec `debug.keystore` (versionné, même clé à chaque build : un nouvel APK s'installe par-dessus
l'ancien sans perdre l'adresse ni le jeton), HTTP en clair autorisé. Mise à jour manuelle : télécharger
l'artefact et installer l'APK.

Quand les minutes GitHub sont épuisées (`scripts/ci-local.ps1 on`), il tourne sur le PC, runner `pc-aidp`,
avec les outils de `D:\DevTools\android` : `jdk17` (Temurin 17) et `sdk` (SDK 37, build-tools 35 et 36,
NDK 27), plus la cible Rust `aarch64-linux-android`.

## Build local

Prérequis : Node, JDK 17, Android SDK + NDK (`ANDROID_HOME`, `NDK_HOME`), Rust avec la cible `aarch64-linux-android`.

```bash
cd src/aidp-studio && npm ci && cd ../aidp-android
npm ci
npm run tauri -- android init
npm run tauri -- icon src-tauri/icons/icon.json
npm run tauri -- android build --debug --apk --target aarch64
```

`src-tauri/gen/` est généré (non versionné).
