# aidp-launcher

Petit lanceur egui pour piloter le daemon AIDP, le front web (aidp-studio) et aidp-desk, avec panneau Git et reconstruction automatique.

## Build

```
cd src\aidp-launcher
cargo build --release
copy target\release\aidp-launcher.exe D:\AIDP\bin\
```

## Configuration

`aidp-launcher.json` est créé à côté de l'exe au premier lancement (modifiable aussi dans le panneau Settings). Un fichier illisible ou invalide n'est jamais remplacé : le journal affiche l'erreur et les valeurs par défaut servent jusqu'à sa correction.
Champs :
`repo_root`, `daemon_pid_file`, `bin_dir`, `daemon_url`, `web_cmd`, `web_url`, `desk_args`, `autostart {daemon, web, desk}`, et pour le daemon (valeurs par défaut = celles de `start-daemon.ps1`) :

| champ | défaut | rôle |
|---|---|---|
| `gateway_dir` | `D:\AIDP\gateway` | `AIDP_GATEWAY_DIR`, logs `daemon.out.log` / `daemon.err.log` |
| `skill_root` | `D:\AIDP\skill` | `AIDP_SKILL_ROOT` |
| `vault` | `D:\AIDP\Vault` | `AIDP_VAULT` |
| `source_root` | `D:\AIDP\src\aidp` | `AIDP_SOURCE_ROOT` |
| `ui_dir` | `D:\AIDP\src\aidp-studio\dist` | `--ui-dir` |
| `lan_access` | `true` | `--bind 0.0.0.0` + `AIDP_UI_TOKEN` |
| `ui_token_file` | `D:\AIDP\gateway\ui-token.txt` | créé (32 octets hex) s'il manque |

`daemon_script` n'existe plus (ancien champ ignoré). `start-daemon.ps1` n'est plus utilisé par le launcher.

Pour ouvrir Studio depuis le téléphone avec le micro (bouton « Dicter »), voir [docs/phone-https.md](../aidp/docs/phone-https.md).

## Démarrage natif, handles, ré-attachement

Aucun PowerShell, `cmd`, `tasklist` ni `taskkill` : les services sont lancés par `CreateProcess` (`std::process::Command`, sans fenêtre) et le launcher garde un HANDLE par service (`src/process_handle.rs`, seul module Win32, `windows-sys`).

- **Daemon** : `<bin_dir>\aidp.exe gateway serve --ui-dir <ui_dir> [--bind 0.0.0.0]`, environnement du script, stdout/stderr vers les logs du `gateway_dir`. Il survit à la fermeture du launcher. Son arbre (sessions d'agents, serveurs node / MCP, git) est rattaché à un job object nommé (`Local\aidp-launcher-daemon`, sans kill-on-close, créé suspendu puis affecté puis repris, avec le même repli que le web) utilisé uniquement pour un arrêt forcé.
- **Web** : `web_cmd` découpé en arguments (espaces ; les guillemets doubles groupent, ex. `"C:\Program Files\nodejs\npm.cmd" run dev` ; `desk_args` suit la même règle), lancé dans `src/aidp-studio`, sortie vers `aidp-launcher-data\web.out.log` / `web.err.log`. `npm` est résolu en `npm.cmd` (CreateProcess lance alors `cmd.exe` en interne, inévitable pour un `.cmd`). L'arbre de processus est rattaché à un job object nommé (`Local\aidp-launcher-web`, sans kill-on-close) utilisé uniquement pour l'arrêter. Le processus est créé suspendu (`CREATE_SUSPENDED`), son fichier PID est écrit, il est affecté au job, puis repris (threads via Toolhelp, `process_handle.rs`) : aucun enfant ne peut échapper au job. Si le launcher meurt entre la création et la reprise, le processus suspendu est ré-attaché au démarrage suivant (affiché « running » ; Stop ou Restart le tue ; aucune détection automatique de l'état suspendu). Si une de ces étapes échoue, le processus suspendu est tué et le lanceur retombe sur l'ancien chemin (démarrage puis affectation), avec une ligne dans le journal.
- **Desk** (Tauri, `src/aidp-desk-web`) : `<bin_dir>\aidp-desk.exe <desk_args>`, sortie vers `aidp-launcher-data\desk.out.log` / `desk.err.log`. Pas de job object, volontairement : desk lance les shells PTY de l'utilisateur, des helpers de notification et l'ouverture d'URL (le navigateur ouvert se retrouverait dans le job et serait tué avec lui). Arrêt = `TerminateProcess` du processus principal.
- **Journaux** : web et desk écrivent dans des fichiers (jamais dans des pipes : ils survivent au launcher et ne doivent pas recevoir de broken pipe). Les fichiers `web.*`, `desk.*` et ceux du daemon (`daemon.*.log`) sont, à chaque démarrage, d'abord renommés en `<nom>.prev.log` (`web.out.log` devient `web.out.prev.log` ; une seule génération, la précédente `.prev.log` est remplacée ; renommage, pas de copie) puis recréés vides : la sortie de l'exécution précédente (le plantage qui a motivé le redémarrage) reste donc lisible. Chaque fichier courant est borné à une exécution. Si le renommage échoue (typiquement un descendant orphelin de l'exécution précédente, qui a hérité du handle du log, tient encore le fichier ; ou `.prev.log` ouvert ailleurs), le démarrage n'est JAMAIS refusé : cette exécution écrit dans un fichier neuf à nom unique `<nom>.<AAAAMMJJTHHMMSSZ>.log` (UTC, `-2`, `-3`… si le nom existe), une ligne du journal dit lequel et pourquoi, le suivi du journal lit ce fichier-là, et l'ancien fichier n'est ni tronqué ni touché. Au plus 5 fichiers de repli par flux sont gardés : au démarrage d'un service (opération, pas au repos), un listage borné du dossier supprime les plus anciens (au mieux, jamais fatal ; un fichier tenu par un orphelin est ignoré). Le panneau de journal les lit (offset mémorisé, lecture incrémentale, au plus 64 Ko par passage, aucun listage de dossier) uniquement pendant une opération lancée depuis le launcher (voir « Alimentation du journal »), jamais en tâche de fond. Lignes préfixées `[web]`, `[web:err]`, `[daemon]`, etc. Mode de partage (Windows) : les fichiers donnés à l'enfant (et donc hérités par ses descendants) sont ouverts en `FILE_SHARE_READ` seul (lecture permise à tous, écriture / suppression / renommage refusés tant qu'un processus les tient). Choix : avec `FILE_SHARE_DELETE` (défaut de `std` : READ|WRITE|DELETE) le renommage réussirait sous un écrivain vivant et l'orphelin continuerait d'écrire dans ce qui devient `.prev.log` (exécution précédente mêlée à un traînard, remplacement suivant de `.prev.log` en échec de toute façon) ; avec READ seul rien n'est jamais tronqué ni mêlé, et l'échec du renommage est absorbé par le fichier de repli. Le suivi du journal ouvre en lecture seule avec le partage par défaut de `std` (READ|WRITE|DELETE) : il ne gêne jamais l'enfant. Héritage de handles : `std` n'hérite que des trois handles stdio (stdin nul, les deux fichiers), les autres handles du launcher (job, processus) sont non héritables.
- Au lancement, un fichier PID par service est écrit (`daemon_pid_file`, `aidp-launcher-data\web.pid` et `desk.pid` à côté de l'exe) : deux lignes, PID puis heure de création du processus (FILETIME), y compris `daemon.pid` : les autres outils ne doivent lire que la PREMIÈRE ligne (`start-daemon.ps1` le fait ; la vérification du daemon de `aidp vault archive-legacy` aussi). Une seule ligne (ancien script) reste acceptée en lecture.
- **Ré-attachement** (redémarrage du launcher) : `OpenProcess`, puis vérification de l'identité (heure de création via `GetProcessTimes` ; pour un fichier PID sans heure, chemin de l'image via `QueryFullProcessImageNameW`). PID réutilisé, périmé (erreur « processus inexistant ») ou illisible = arrêté, fichier supprimé. Le handle de ré-attachement n'a que les droits minimaux (`SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION` : attente, heure de création, chemin de l'image), accordés même pour un daemon lancé en administrateur : il reste affiché « running » et surveillé. `PROCESS_TERMINATE` n'est demandé qu'au moment d'un arrêt forcé ; s'il est refusé, le journal indique « cannot terminate: access denied », le service reste « running », et le daemon s'arrête toujours par sa route HTTP. (Le handle d'un processus que le launcher vient de lancer a tous les droits : terminate, `PROCESS_SET_QUOTA` pour le job object, `PROCESS_QUERY_INFORMATION` pour `WaitForInputIdle`.) Toute autre erreur d'ouverture (seul `ERROR_INVALID_PARAMETER` = processus inexistant) garde le fichier : le service est affiché « running » mais non gérable, un message l'indique dans le journal, Stop explique qu'il faut l'arrêter à la main et Start refuse de lancer une seconde instance (il re-teste le fichier à chaque essai).
- **Surveillance** : un thread par processus bloqué sur `WaitForSingleObject(INFINITE)` prévient l'UI à la sortie. Si l'attente elle-même échoue (`WAIT_FAILED`), l'état est inconnu : une ligne de journal, le service passe en « non gérable » (fichier gardé), pas de boucle. Pas de sondage de statut ni de minuterie au repos (les seules pauses sont les `sleep` ponctuels d'une opération : 1,5 s entre deux autostarts, 0,8 s après l'arrêt avant un build s'il y a eu un arrêt, tous deux dans un thread de travail et une seule fois) : l'UI ne se redessine que sur message ou pendant une opération.
- **Arrêt** : daemon = arrêt propre. Le launcher envoie `POST /api/gateway/shutdown` sur 127.0.0.1 (port de `daemon_url`, en-tête `X-Aidp-Token` si `lan_access`), puis attend la sortie du processus via son handle (30 s, le temps que le daemon arrête sessions et flows ; aucun sondage HTTP). Si la requête échoue (daemon pas encore à l'écoute, route absente, refus), attente de 2 s puis `TerminateProcess` ; idem si les 30 s sont dépassées. Le journal indique « arrêt propre demandé », puis « arrêté proprement » ou « arrêt forcé après N s ». Restart et « stop services on exit » passent par le même chemin. Si l'arrêt propre échoue ou expire, l'arrêt forcé termine le JOB du daemon (`TerminateJobObject` : le daemon et tout son arbre), pas seulement le processus principal ; le journal l'indique. Risque assumé : les sessions d'agent lancées par le daemon sont tuées lors d'un arrêt forcé, c'est le sens de « forcé ». Un daemon ré-attaché qui n'est dans aucun job (lancé par un ancien launcher, vérifié par `IsProcessInJob`) garde l'ancien comportement (processus principal seul) et le journal le dit (« only the main process is terminated, its descendants may survive »). Le web (`TerminateJobObject` + processus) et desk (`TerminateProcess`) : attente 5 s.
- **Identité avant kill** : un handle ré-attaché qui obtient le droit de terminer à la demande re-vérifie l'identité du processus : heure de création si elle est connue ; sinon chemin de l'image (celui vu à l'ouverture). Si l'identité ne peut pas être établie (ni l'un ni l'autre), le kill est refusé avec un message explicite (« identity of the process could not be verified »), le service reste « running » et surveillé.

Limites : un daemon lancé par un ancien launcher n'est pas dans un job (arrêt forcé = processus principal seul) ; un service lancé à la main (ou par un ancien script) n'est pas suivi et apparaît arrêté ; le daemon lancé par l'ancien script (fichier PID sans heure de création) est ré-attaché seulement si l'image est `<bin_dir>\aidp.exe`.

## Utilisation

- Au lancement, les services cochés dans `autostart` démarrent (daemon, web, desk).
- Panneau Services : statut (mis à jour par événement), Start / Stop / Restart, Start all / Stop all.
- Panneau Git : Fetch, Update (`pull --ff-only`), choix de branche + Switch. Refusé si l'arbre est sale. Après un changement de HEAD, les cibles à reconstruire sont déduites des fichiers modifiés (`src/aidp/` daemon, `src/aidp-desk-web/` desk, `src/aidp-studio/` web + desk (le desk Tauri embarque Studio), avec `npm ci` si package*.json change ou si `node_modules` est plus ancien que `package-lock.json`).
- Boutons Rebuild daemon / desk / web / all : un seul job à la fois. Les services concernés sont arrêtés, reconstruits, copiés dans `bin_dir`, puis relancés.
- Le journal affiche en direct la sortie des builds et de git (tubes des jobs). Les journaux des services ne sont PAS suivis en direct hors opération.

## Alimentation du journal

Les fichiers de log des services ne sont relus que pendant une opération (Start, Stop, Restart, rebuild puis relance, arrêt à la fermeture), pour les services concernés, une fois par seconde (fenêtre non réduite). Fin de l'opération, avec une dernière lecture, puis plus rien. La fin d'une opération est envoyée par un garde RAII (`jobs::OpGuard`) : retour anticipé et panique (déroulement de la pile) la terminent aussi. Filet de sécurité : une opération non terminée après 5 minutes (`tail_gate::MAX_OP`) est terminée de force avec une ligne de journal. Les builds n'utilisent pas le suivi (sortie par tubes) :

- Stop (et phase d'arrêt d'un Restart, « stop services on exit ») : sortie du processus signalée par son handle ; aucune minuterie.
- Start : le thread de surveillance s'arrête quand le service est prêt, ou sort, ou après 10 s au plus : desk = `WaitForInputIdle` sur le handle (Windows) ; daemon = un `GET /api/health` en boucle toutes les 500 ms sur 127.0.0.1 ; web = un GET sur `web_url` ; ou sortie du processus (handle). Hors Windows le desk n'a que la borne de 10 s.
- Un service qui s'arrête de lui-même (notification du thread d'attente) : une seule lecture finale pour voir la raison.

Au repos : aucune lecture de fichier, aucun appel de métadonnées, aucune minuterie, aucun repaint périodique. Les offsets sont mémorisés (seuls les nouveaux octets sont lus) et remis à zéro au démarrage d'un service (fichiers tronqués). Les lignes écrites par un service hors opération n'apparaissent qu'à la lecture suivante (au prochain Start/Stop), dans la limite de 64 Ko.

- "stop services on exit" arrête les services à la fermeture (désactivé par défaut) : la fermeture est suspendue, les services en cours sont arrêtés en parallèle (durée = celle du plus lent, le daemon, au plus ~35 s) avec « arrêt en cours… » affiché, puis la fenêtre se ferme.
