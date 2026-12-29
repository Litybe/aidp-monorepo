# Comment exploiter AIDP : daemon, Studio, launcher et Desk ?

## Comment lancer AIDP ?

- **Launcher** (usage courant) : `D:\AIDP\bin\aidp-launcher.exe` démarre le daemon, le front web et le Desk selon
  `autostart`. Réglages dans `aidp-launcher.json`, à côté de l'exe : [README du launcher](../src/aidp-launcher/README.md).
- **Daemon seul** : `aidp gateway serve --ui-dir D:\AIDP\src\aidp-studio\dist` ; `aidp gateway status`, `aidp gateway stop`.
- **Studio** : servi par le daemon sur `/` ([README](../src/aidp-studio/README.md)). Il sert le dossier `--ui-dir` : un build
  fait ailleurs n'apparaît qu'une fois copié là.
- **Desk** : [README](../src/aidp-desk-web/README.md).
- **Instance de développement** isolée (`:3002`) : [agents.md](agents.md). Ne pas écrire sur le daemon de production pendant des tests.

## Quels ports, quel dossier d'état, quel token ?

| Élément | Valeur |
|---|---|
| Daemon | `http://127.0.0.1:3001` (`--port`, `--bind`) |
| Dossier d'état (gateway dir) | `--state-dir`, sinon `AIDP_GATEWAY_DIR`, sinon `~/.aidp/gateway` ; sur ce PC `D:\AIDP\gateway` |
| Token | `AIDP_UI_TOKEN`, envoyé en Bearer. Lancé par le launcher avec `lan_access`, il vient de `D:\AIDP\gateway\ui-token.txt` (créé s'il manque), pas de votre variable utilisateur. |
| Vault, skill | `AIDP_VAULT`, `AIDP_SKILL_ROOT` (`D:\AIDP\Vault`, `D:\AIDP\skill` par défaut dans le launcher) |

## Comment ouvrir l'accès LAN ou Tailscale ?

`aidp gateway serve` écoute sur `127.0.0.1` ; une écoute hors boucle locale est refusée sans un `AIDP_UI_TOKEN` assez long.
**Attention : le launcher a `lan_access: true` par défaut** (`--bind 0.0.0.0`). Le mettre à `false` pour rester local.
Détail : [gateway-api.md](../src/aidp/docs/gateway-api.md), « LAN access ». Depuis le téléphone, en HTTPS et sans exposer le
LAN : [phone-https.md](../src/aidp/docs/phone-https.md).

## Comment mettre à jour ?

- Release : détection, téléchargement, application par le launcher et retour arrière dans [release.md](release.md).
- Depuis les sources : `bootstrap.ps1` compile et installe `aidp` ([README](../src/aidp/README.md)) ; le launcher a des
  boutons Rebuild. Après un merge qui ajoute une action au daemon ou un champ aux templates, installer le binaire ET mettre
  à jour le checkout du skill (`git pull --ff-only` dans `D:\AIDP`) : l'un sans l'autre ne suffit pas.

## Comment vérifier qu'un build vient bien du bon commit ?

L'heure du binaire ou du `dist/` ne le prouve pas. Pour une release, `manifest.json` porte le `commit` et le sha256 de
chaque fichier. Pour un build local, comparer la version (`aidp --version`, `GET /api/health`) et vérifier que la
fonctionnalité attendue est dans le bundle servi ou dans le comportement du daemon ; la version seule ne change pas à
chaque commit.

## Où sont les logs ?

| Fichier | Contenu |
|---|---|
| `<gateway dir>\daemon.out.log`, `daemon.err.log` | Daemon lancé par le launcher ; l'exécution précédente est en `.prev.log`. |
| `aidp-launcher-data\web.*.log`, `desk.*.log` (à côté du launcher) | Front web et Desk. |
| `<gateway dir>\updates\last-error.json` | Dernière mise à jour en échec. |

`aidp doctor` contrôle l'installation, dont la compatibilité avec le skill.
