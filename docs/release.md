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

`files` couvre tout le zip sauf `manifest.json` lui-même ; `path` relatif à la racine du zip, séparateur `/`.
