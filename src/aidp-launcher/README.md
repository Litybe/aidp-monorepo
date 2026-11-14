# aidp-launcher

Petit lanceur egui pour piloter le daemon AIDP, le front web (aidp-studio) et aidp-desk, avec panneau Git et reconstruction automatique.

## Build

```
cd src\aidp-launcher
cargo build --release
copy target\release\aidp-launcher.exe D:\AIDP\bin\
```

## Configuration

`aidp-launcher.json` est créé à côté de l'exe au premier lancement (modifiable aussi dans le panneau Settings) :
`repo_root`, `daemon_script`, `daemon_pid_file`, `bin_dir`, `daemon_url`, `web_cmd`, `web_url`, `desk_args`, `autostart {daemon, web, desk}`.

## Utilisation

- Au lancement, les services cochés dans `autostart` démarrent (daemon, web, desk).
- Panneau Services : statut (rafraîchi toutes les 2 s), Start / Stop / Restart, Start all / Stop all.
- Panneau Git : Fetch, Update (`pull --ff-only`), choix de branche + Switch. Refusé si l'arbre est sale. Après un changement de HEAD, les cibles à reconstruire sont déduites des fichiers modifiés (`src/aidp/` daemon, `src/aidp-desk/` desk, `src/aidp-studio/` web, avec `npm ci` si package*.json change).
- Boutons Rebuild daemon / desk / web / all : un seul job à la fois. Les services concernés sont arrêtés, reconstruits, copiés dans `bin_dir`, puis relancés.
- Le journal affiche en direct la sortie des builds, de git et des services ([web], [desk]).
- "stop services on exit" arrête les services à la fermeture (désactivé par défaut).
