---
name: aidp-providers-setup
description: >
  Assistant interactif (Windows, PowerShell) pour installer et declarer les
  providers d'aidp : Gemini CLI, FreeLLMAPI (routeur local de LLM gratuits, ancien Free-LLM),
  creation des comptes et cles gratuits, config ~/.aidp/config.json et routage
  automatique, puis verification de chaque lien. A utiliser quand l'utilisateur
  parle d'installer ou configurer Gemini CLI, FreeLLMAPI, Free-LLM, free-llm, du provider free ou
  gemini, du routage auto d'aidp, ou de "setup des providers".
---

# Setup des providers aidp (Windows / PowerShell)

Reference de la config aidp : `src/aidp/docs/providers.md` (alias Claude, runner Gemini, routage automatique). Ne rien inventer hors de ce document ; ne pas en recopier les tableaux.

## Regles de conduite

- Parler francais, ton direct et bref, sans emoji.
- Checklist de phases 0 a 6 (ci-dessous). Au depart, detecter ce qui est deja fait (commandes presentes, cle `FREELLMAPI_KEY`, entrees de config) et sauter les etapes terminees : le skill est relancable.
- Une etape a la fois : lancer la commande de controle, lire le resultat, puis continuer. Ne jamais dire qu'une etape fonctionne sans avoir lance son controle dans cette session. En cas d'echec : montrer l'erreur, diagnostiquer (dashboard, logs, codes de sortie), proposer le correctif, ne pas avancer en silence.
- Annoncer en une ligne avant d'executer tout ce qui modifie la machine : installation de FreeLLMAPI (Docker ou npm), ecriture de `~/.aidp/config.json`, redemarrage du daemon.
- **Secrets** : ne jamais demander de cle (fournisseur ou routeur) dans le chat, ne jamais en afficher une, ne jamais en ecrire dans un fichier du depot ni dans une commande que la transcription garderait. L'utilisateur ajoute lui-meme les cles fournisseurs dans le dashboard (page Keys) et definit lui-meme `FREELLMAPI_KEY` ; Claude verifie ensuite via le dashboard ou `npx freellmapi keys list`/`test <platform>` (masque).
- FreeLLMAPI ne s'utilise avec Claude Code QUE via le provider `free` d'aidp (runner claude, `ANTHROPIC_BASE_URL` + `ANTHROPIC_AUTH_TOKEN` injectes par lancement). Ne jamais ecrire `~/.claude/settings.json` ni de variable `ANTHROPIC_*` globale. `free` et `claude` (abonnement Anthropic) coexistent : env par processus, abonnement intact.

## Phase 0 - Prerequis

Controler : `node --version` (>= 20 pour Gemini CLI, >= 20 pour FreeLLMAPI), `npm --version`, `claude --version`, `aidp --version`.
aidp doit etre >= 8.0.0 (provider `gemini`, routage `auto`, carte Fournisseurs). Sinon : demander a l'utilisateur de mettre a jour la branche et de lancer `bootstrap.ps1` depuis `D:\AIDP\src\aidp`, puis revenir.

## Phase 1 - Installer FreeLLMAPI

Migration si Free-LLM etait installe : `free-llm service uninstall` (si installe), `npm uninstall -g free-llm`, puis mettre a jour `providers.free` (phase 5).
Choisir, annoncer, puis installer (https://github.com/tashfeenahmed/freellmapi, MIT) :
- Windows, le plus simple : application Microsoft Store ou `.exe` des Releases (le port de l'app peut differer : lire l'URL de base dans le dashboard ou la zone de notification).
- Docker : `git clone https://github.com/tashfeenahmed/freellmapi.git`, `cd freellmapi`, `.env` avec `ENCRYPTION_KEY=<openssl rand -hex 32>` et `PORT=3001`, puis `docker compose up -d`.
- Node 20+ : `npm install`, `.\scripts\dev-bootstrap.ps1`, `npm run dev` (production : `npm run build` puis `node server/dist/index.js`).
Installation serveur : ouvrir `http://localhost:3001` et creer le compte du dashboard (e-mail + mot de passe). URL de base pour aidp : `http://127.0.0.1:3001`.

## Phase 2 - Comptes et cles gratuits

Claude ne peut pas creer de compte. La liste des fournisseurs gratuits (Groq, Google, OpenRouter...) change souvent : la lire dans la page Keys du dashboard, ne jamais la coder en dur. 2 ou 3 cles suffisent pour commencer.

Pour chaque fournisseur choisi par l'utilisateur :
1. Donner le lien d'inscription et dire ce qu'il exige (e-mail, telephone, carte).
2. Dire ou creer la cle chez le fournisseur.
3. L'utilisateur l'ajoute lui-meme dans le dashboard (page Keys), puis ordonne la Fallback Chain ; alternative CLI : `npx freellmapi keys add|list|remove|test <platform>` avec `FREELLMAPI_DASHBOARD_TOKEN`. Attendre sa confirmation.
4. Controler : `npx freellmapi keys list` puis `keys test <platform>`. Diagnostiquer une cle refusee, ne pas forcer.

Un seul compte par fournisseur : ne pas aider a en creer plusieurs pour contourner les limites. Rappeler une fois que chaque offre gratuite a ses propres conditions (usage personnel, limites de debit, usage des donnees).

## Phase 3 - Cle client et test de chaine

1. Cle client unifiee `freellmapi-...` : a copier depuis l'en-tete de la page Keys (ou "Copy Key" du menu de la zone de notification). L'utilisateur la definit lui-meme, sans la coller dans le chat : `[Environment]::SetEnvironmentVariable('FREELLMAPI_KEY', '<cle>', 'User')`.
2. Verification (sans afficher la cle), l'en-tete `X-Routed-Via: <plateforme>/<modele>` indique le fournisseur reel :
```powershell
$r = Invoke-WebRequest -Method Post -Uri http://127.0.0.1:3001/v1/messages -Headers @{ Authorization = "Bearer $env:FREELLMAPI_KEY"; 'anthropic-version' = '2023-06-01' } -ContentType 'application/json' -Body '{"model":"auto","max_tokens":32,"messages":[{"role":"user","content":"bonjour"}]}'
$r.Headers['X-Routed-Via']
```
Une valeur affichee = OK. Modeles : `auto`, `auto:fast`, `auto:smart`, `auto:<profil>`, `fusion` ou un id precis (pas de `auto:coding`).

## Phase 4 - Gemini CLI

1. Si `gemini --version` echoue : annoncer puis `npm install -g @google/gemini-cli`.
2. L'utilisateur lance `gemini` une fois et choisit "Login with Google" avec le compte qui porte l'abonnement Google AI Pro. Jamais de `GEMINI_API_KEY` (l'abonnement ne s'applique pas a l'API). Google AI Plus ne donne pas les quotas du CLI.
3. Controle decisif (c'est ce que lance aidp) :
```powershell
$env:GOOGLE_GENAI_USE_GCA='true'; "bonjour" | gemini --output-format stream-json
```
Attendu : des lignes JSON, premiere = evenement `init`, derniere = `result` avec `"status":"success"`.
   - Code 41 : non authentifie, refaire l'etape 2.
   - Code 55 : espace de travail non approuve ; correctif documente par le CLI : option `--skip-trust` ou variable `GEMINI_CLI_TRUST_WORKSPACE=true` (dans aidp, a mettre dans le `env` du provider `gemini`).
4. Quotas : dans une session interactive, `/stats` ; `/auth` pour se reconnecter si les quotas Pro ne sont pas reconnus.

**Mise en garde a dire honnetement** : la page de depreciation de Google (developers.google.com/gemini-code-assist/docs/deprecations/code-assist-individuals, maj 2026-10-09) indique que depuis le 18 juin 2026 "Login with Google" ne sert plus les comptes individuels Google AI Pro/Ultra dans le Gemini CLI et renvoie vers l'Antigravity CLI, alors que les pages d'authentification et de quotas du Gemini CLI decrivent encore la connexion AI Pro (1 500 requetes/jour). Les sources se contredisent : le controle de l'etape 3 tranche. S'il echoue parce que la connexion est refusee : ARRETER la partie Gemini, le dire clairement a l'utilisateur, lui demander de le signaler (le runner Gemini d'aidp devrait etre adapte a l'Antigravity CLI), et ne PAS basculer sur une cle API. Continuer avec `free` et `claude` seulement : ne pas declarer `gemini` dans la phase 5, et retirer `gemini` des chaines de routage.

## Phase 5 - Config aidp

Fichier : `~/.aidp/config.json` (`C:\Users\<user>\.aidp\config.json`), peut deja contenir d'autres cles (ex. `vault`) : FUSIONNER, jamais ecraser. Entrees (syntaxe exacte dans `providers.md`, sections Claude aliases, Gemini runner, Automatic routing) :
- `providers.free` : `runner: "claude"`, `env` (`ANTHROPIC_BASE_URL` = `http://127.0.0.1:3001`), `env_from` (`ANTHROPIC_AUTH_TOKEN` -> `FREELLMAPI_KEY`, le NOM d'une variable d'environnement du daemon qui porte la cle client FreeLLMAPI ; la cle n'est pas dans `config.json`), `models` fable/opus -> `auto:smart`, sonnet -> `auto`, haiku -> `auto:fast`. Variante : `env.ANTHROPIC_AUTH_TOKEN` litteral (`$LiteralKey = $true` dans le script) ; la cle est alors en clair dans `config.json` et `config.json.bak`.
- `providers.gemini` : `runner: "gemini"`, `env` `GOOGLE_GENAI_USE_GCA: "true"`, `models` fable/opus/sonnet -> `pro`, haiku -> `flash`.
- `routing` de depart : chaine par defaut gemini, free, claude ; regle planner/reviewer -> claude, gemini, free ; opus/fable -> claude, gemini, free ; haiku -> free, gemini, claude ; `min_prompt_chars` 60000 -> gemini, claude, free.

Avant le script, mettre la cle client FreeLLMAPI dans l'environnement du daemon (variante `env_from` ; sans objet avec `$LiteralKey`). Annoncer, puis lancer, sans rien afficher :
```powershell
[Environment]::SetEnvironmentVariable('FREELLMAPI_KEY', '<cle saisie par l utilisateur>', 'User')
```
Attention, dire honnetement : `SetEnvironmentVariable(..., 'User')` range la cle client FreeLLMAPI EN CLAIR dans l'environnement utilisateur Windows (registre `HKCU\Environment`), lisible par tout processus lance sous ce compte. C'est mieux que le fichier `config.json` (qui est copie en `.bak` et lu par l'API de reglages), mais ce n'est pas un coffre : la cle ne protege qu'un routeur local sur `127.0.0.1`, d'ou un risque limite. Le daemon ne voit pas la variable tant qu'il n'a pas ete REDEMARRE depuis un terminal ouvert apres cette commande. La carte "Fournisseurs et routage des modeles" de Studio (Reglages) et de aidp-desk montre ensuite `FREELLMAPI_KEY` comme "definie dans le daemon" ou non : c'est le controle.

Voie recommandee : la carte "Fournisseurs et routage des modeles" de Studio (Reglages) ou de aidp-desk, ou `PUT /api/settings/providers` (voir `docs/gateway-api.md`), depuis le PC du daemon. Elles ne reecrivent que `providers` et `routing`, sans aller-retour JSON sur les autres cles. Le script ci-dessous est le secours.

Limites du script, a dire a l'utilisateur : (1) `ConvertFrom-Json` de PowerShell 7 convertit en `DateTime` les chaines qui ressemblent a une date ISO et `ConvertTo-Json` les reecrit autrement : une cle sans rapport (ex. un horodatage) peut etre alteree ; utiliser `-DateKind String` si la version le permet (PowerShell 7.5+), sinon ne pas aller-retourner le fichier et passer par la carte ou l'API. (2) `-Depth` doit couvrir la structure la plus profonde du fichier existant (le script met 10) : au-dela, `ConvertTo-Json` aplatit la structure au-dela (simple avertissement). Verifier le fichier apres ecriture.

Procedure : 1) lancer le script ci-dessous avec `$Apply=$false` (montre ce qui sera ajoute ou conserve, sans rien ecrire ni afficher la cle) ; 2) montrer ce resultat a l'utilisateur et obtenir son accord ; 3) annoncer, relancer avec `$Apply=$true` (copie de sauvegarde horodatee `config.json.<date>.bak`, ecriture UTF-8 sans BOM). Une entree deja presente n'est remplacee que si l'utilisateur est d'accord (`$Replace=$true`). Si Gemini est bloque (phase 4), retirer l'entree `gemini` et ses mentions dans les chaines avant de lancer. Ne pas toucher a `providers.default` sans accord : `auto` n'agit que via `--provider auto`, un `provider: auto` de stage ou `providers.default: "auto"`, a proposer a l'utilisateur.

```powershell
$ErrorActionPreference = 'Stop'
$Apply = $false; $Replace = $false; $LiteralKey = $false
$cfgPath = Join-Path $env:USERPROFILE '.aidp\config.json'
$raw = if (Test-Path $cfgPath) { Get-Content $cfgPath -Raw -Encoding UTF8 } else { '' }
$cfg = if ($raw -and $raw.Trim()) { $raw | ConvertFrom-Json } else { [pscustomobject]@{} }
function Put($o, $n, $v) { if ($o.PSObject.Properties[$n]) { $o.$n = $v } else { Add-Member -InputObject $o -NotePropertyName $n -NotePropertyValue $v } }
if (-not $cfg.PSObject.Properties['providers']) { Put $cfg 'providers' ([pscustomobject]@{}) }
$free = [ordered]@{ runner = 'claude'
  env = [ordered]@{ ANTHROPIC_BASE_URL = 'http://127.0.0.1:3001' }
  env_from = [ordered]@{ ANTHROPIC_AUTH_TOKEN = 'FREELLMAPI_KEY' }
  models = [ordered]@{ fable = 'auto:smart'; opus = 'auto:smart'; sonnet = 'auto'; haiku = 'auto:fast' } }
if ($LiteralKey) {
  $key = $env:FREELLMAPI_KEY
  if (-not $key) { throw 'FREELLMAPI_KEY absente' }
  $free.env.ANTHROPIC_AUTH_TOKEN = $key
  $free.Remove('env_from') }
$gemini = [ordered]@{ runner = 'gemini'
  env = [ordered]@{ GOOGLE_GENAI_USE_GCA = 'true' }
  models = [ordered]@{ fable = 'pro'; opus = 'pro'; sonnet = 'pro'; haiku = 'flash' } }
$routing = [ordered]@{ default = @('gemini', 'free', 'claude'); rules = @(
  [ordered]@{ name = 'decisions'; when = [ordered]@{ roles = @('planner', 'reviewer') }; use = @('claude', 'gemini', 'free') },
  [ordered]@{ name = 'heavy'; when = [ordered]@{ tiers = @('opus', 'fable') }; use = @('claude', 'gemini', 'free') },
  [ordered]@{ name = 'mechanical'; when = [ordered]@{ tiers = @('haiku') }; use = @('free', 'gemini', 'claude') },
  [ordered]@{ name = 'big-input'; when = [ordered]@{ min_prompt_chars = 60000 }; use = @('gemini', 'claude', 'free') }) }
foreach ($e in @(@('free', $free), @('gemini', $gemini))) {
  if ($cfg.providers.PSObject.Properties[$e[0]] -and -not $Replace) { "= providers.$($e[0]) existe deja : conserve" }
  else { Put $cfg.providers $e[0] ([pscustomobject]$e[1]); "+ providers.$($e[0])" } }
if ($cfg.PSObject.Properties['routing'] -and -not $Replace) { '= routing existe deja : conserve' }
else { Put $cfg 'routing' ([pscustomobject]$routing); '+ routing' }
if ($Apply) {
  if (Test-Path $cfgPath) { Copy-Item $cfgPath "$cfgPath.$(Get-Date -Format yyyyMMdd-HHmmss).bak" }
  New-Item -ItemType Directory -Force (Split-Path $cfgPath) | Out-Null
  [System.IO.File]::WriteAllText($cfgPath, ($cfg | ConvertTo-Json -Depth 10), (New-Object System.Text.UTF8Encoding($false)))
  'config ecrite' }
```

Apres l'ecriture : annoncer et redemarrer le daemon aidp (commande exacte a verifier avec `aidp --help` ; `aidp doctor` indique s'il tourne). Chaque `$Apply=$true` laisse une copie `config.json.<date>.bak` horodatee qui n'est jamais purgee : avec `$LiteralKey` elles contiennent la cle client FreeLLMAPI en clair. Les supprimer apres verification (`Remove-Item "$env:USERPROFILE\.aidp\config.json.*.bak"`, en gardant au plus la derniere si besoin) et, si une cle a deja ete copiee ailleurs que dans `config.json`, la regenerer. Avec `env_from`, le fichier ne contient que le nom `FREELLMAPI_KEY`. Avec `$LiteralKey`, il contient la cle client FreeLLMAPI en clair (et sa copie `.bak`) : le garder prive. Les modifications faites ensuite par la carte Fournisseurs de Studio ou de aidp-desk sont prises en compte par le daemon sans redemarrage ; une modification a la main du fichier ne l'est qu'au redemarrage.

## Phase 6 - Verification finale

Lancer chacune, lire le resultat :
1. `aidp doctor` (check `providers` : binaire trouve, repond a `--version`).
2. `aidp agents run --provider free --prompt "bonjour"`
3. `aidp agents run --provider gemini --prompt "bonjour"` (sauf si bloque en phase 4)
4. `aidp agents route --role planner --model opus --kind stage` (regle et chaine attendues : `decisions`, claude en premier)
5. `aidp agents run --provider auto --model haiku --prompt "bonjour"`

Terminer par un tableau : lien (Claude, FreeLLMAPI + cles, Gemini, config aidp, routage) / etat (fonctionne, bloque, non verifie) / prochaine action. Ne mettre "fonctionne" que pour ce dont le controle a ete lance et reussi dans cette session.
