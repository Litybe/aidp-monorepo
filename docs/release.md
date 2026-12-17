# Release de la suite AIDP

Version unique = `version` de `src/aidp/Cargo.toml`. Le script aligne aussi `aidp-launcher`, `aidp-desk-web` (Cargo.toml + tauri.conf.json) et `aidp-studio/package.json`.

```powershell
# depuis le clone du monorepo (git + gh authentifié)
.\scripts\release.ps1 [-Bump patch|minor|major] [-DryRun] [-SkipBuild]
# ou, sans dépendre de la politique d'exécution locale :
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\release.ps1 [-Bump minor] [-DryRun]
```

- Worktree persistant `W:/wt/aidp/release` (`target/` conservé), calé sur `origin/main`.
- Hors `-DryRun` : branche `release/vX.Y.Z` (commit local `chore(release): vX.Y.Z`, sans push), puis build + paquet, puis push, PR, merge, et seulement alors tag annoté + `gh release create --generate-notes`. Si le build échoue, rien n'est poussé : `main` ne porte pas de bump orphelin.
- `-DryRun` : bump local + build + zip dans `W:/wt/aidp/release/out/`, pas de commit, rien de distant.
- `-SkipBuild` : réutilise les binaires/dist déjà construits (erreur s'ils manquent).
- Aucune CI : tout se construit en local. Ne touche pas à `D:/AIDP/bin`.

## Assets de la release

- `aidp-suite-vX.Y.Z-windows-x64.zip` : `bin/aidp.exe`, `bin/aidp-desk.exe`, `bin/aidp-launcher.exe`, `studio/dist/**`, `manifest.json` (chemins en `/`).
- `manifest.json` publié aussi séparément (l'updater le lit sans télécharger le zip).

## Format de `manifest.json` (contrat updater)

```json
{
  "version": "8.4.1",
  "commit": "<sha du commit de merge>",
  "files": [{ "path": "bin/aidp.exe", "sha256": "<hex minuscule>", "size": 123 }]
}
```

`files` couvre tout le zip sauf `manifest.json` lui-même ; `path` relatif à la racine du zip, séparateur `/`. Le fichier est écrit en UTF-8 sans BOM.

## Flux de mise à jour (daemon + launcher + Studio)

1. **Détection** (daemon) : `GET /api/update` lit la dernière release via `gh release view` (cache 1 h, thread dédié). Version plus récente que `CARGO_PKG_VERSION` : téléchargement immédiat.
2. **Téléchargement** (daemon) : `gh release download` du `manifest.json` et du zip, extraction (`System32\tar.exe`) dans `<gateway_dir>/updates/<version>.tmp`, vérification taille + sha256 de chaque fichier du manifest, puis renommage en `<version>/`. Échec : dossier supprimé, état `error`.
3. **Demande** (Studio → daemon) : bandeau « Nouvelle version X » ; `POST /api/update/apply {when: "idle"|"now"}` (loopback) re-vérifie le paquet et écrit `<gateway_dir>/updates/apply.json` `{version, dir, when, applying}`. Le daemon n'applique rien.
4. **Application** (launcher, poll 2 s de `apply.json`) : `idle` attend `GET /api/update` → `idle: true` (aucun run, rien en file). Puis, seulement pour ce qui change (comparaison octet à octet) : arrêt desk et daemon (graceful), `aidp.exe`/`aidp-desk.exe` : `*.old` supprimé, courant renommé en `.old`, nouveau copié ; `studio/dist` copié dans `<ui_dir>.new`, courant renommé en `.old`, `.new` renommé. Relance daemon puis desk. `apply.json` supprimé.
   - **Desk** : au démarrage il sonde `<url>/api/health` (≤ 2 s) et charge l'UI servie par le daemon (`WebviewUrl::External`, `--url` du launcher), sinon le `dist-desk` embarqué. Le desk n'est donc arrêté/relancé que si `aidp-desk.exe` change : un nouveau `studio/dist` ou un daemon relancé ne recharge que la page (Studio compare sa version de build à `GET /api/health` `version` à chaque (re)connexion SSE, un seul `location.reload` par version du daemon).
5. **Retour arrière** : le nouveau daemon doit répondre à `/api/update` avec `current == version` en 30 s ; sinon `.old` remis, services relancés, erreur écrite dans `updates/last-error.json` (lue par `GET /api/update`, état `error`).
6. **Launcher** : remplacé en dernier (courant → `.old`, nouveau copié, relancé) puis l'ancien quitte sans arrêter les services ; le nouveau les ré-attache par les pidfiles (les job objects n'ont pas `KILL_ON_JOB_CLOSE`).

Un `apply.json` avec `applying: true` trouvé au démarrage du launcher signale une installation interrompue : `last-error.json` est écrit, `apply.json` supprimé.

### Mise à jour automatique au démarrage

Au lancement, le launcher (une seule fois par exécution) attend le daemon, force la vérification GitHub (`POST /api/update/download`), sonde `GET /api/update` (10 min max) puis, si le paquet est `downloaded`, demande `POST /api/update/apply {"when":"idle"}` : le watcher existant installe. Chaque étape est journalisée (« À jour (X) », « Nouvelle version X téléchargée, installation… », erreur). Rien n'est fait si `updates/apply.json` existe déjà. Le launcher relancé par l'auto-remplacement voit `current == latest` : pas de boucle.

Réglage : clé `auto_update_on_start` de `aidp-launcher.json` (défaut `true`, absente = activée), case « Mettre à jour automatiquement au démarrage » dans les réglages du launcher. Studio : bouton « Vérifier les mises à jour » près de la version (même route `POST /api/update/download`). Pendant une vérification sans version plus récente, `state` vaut `downloading` avec `available: false` ; le bandeau reste masqué.
