---
name: aidp-providers-setup
description: >
  Assistant interactif (Windows, PowerShell) pour installer et declarer les
  providers d'aidp : Gemini CLI, Antigravity CLI (agy), Free-LLM (routeur local de LLM gratuits),
  creation des comptes et cles gratuits, config ~/.aidp/config.json et routage
  automatique, puis verification de chaque lien. A utiliser quand l'utilisateur
  parle d'installer ou configurer Gemini CLI, Antigravity CLI (agy), Free-LLM, du provider free ou
  gemini, du routage auto d'aidp, ou de "setup des providers".
---

# Setup des providers aidp (Windows / PowerShell)

Reference de la config aidp : `src/aidp/docs/providers.md` (alias Claude, runner Gemini, routage automatique). Ne rien inventer hors de ce document ; ne pas en recopier les tableaux.

## Regles de conduite

- Parler francais, ton direct et bref, sans emoji.
- Checklist de phases 0 a 6 (ci-dessous). Au depart, detecter ce qui est deja fait (commandes presentes, `free-llm keys`, entrees de config) et sauter les etapes terminees : le skill est relancable.
- Une etape a la fois : lancer la commande de controle, lire le resultat, puis continuer. Ne jamais dire qu'une etape fonctionne sans avoir lance son controle dans cette session. En cas d'echec : montrer l'erreur, diagnostiquer (`free-llm doctor`, codes de sortie), proposer le correctif, ne pas avancer en silence.
- Annoncer en une ligne avant d'executer tout ce qui modifie la machine : installation npm globale, `free-llm service install`, ecriture de `~/.aidp/config.json`, redemarrage du daemon.
- **Secrets** : ne jamais demander de cle (fournisseur ou routeur) dans le chat, ne jamais en afficher une, ne jamais en ecrire dans un fichier du depot ni dans une commande que la transcription garderait. L'utilisateur lance lui-meme `free-llm keys add <provider> <cle>` dans son terminal, ou colle la cle dans le dashboard ; Claude verifie ensuite avec `free-llm keys` (masque) et `free-llm keys test`.
- Ne jamais lancer `free-llm setup claude` : il reecrit `~/.claude/settings.json` et envoie TOUT le trafic Claude Code, abonnement compris, vers les modeles gratuits. aidp choisit par tache. S'il a deja ete lance : `free-llm setup claude --remove`.

## Phase 0 - Prerequis

Controler : `node --version` (>= 20 pour Gemini CLI, >= 18.17 pour Free-LLM), `npm --version`, `claude --version`, `aidp --version`.
aidp doit etre >= 8.0.0 (provider `gemini`, routage `auto`, carte Fournisseurs). Sinon : demander a l'utilisateur de mettre a jour la branche et de lancer `bootstrap.ps1` depuis `D:\AIDP\src\aidp`, puis revenir.

## Phase 1 - Installer Free-LLM

Si `free-llm --version` echoue : annoncer puis `npm install -g github:nejib1/Free-LLM` (alternative : `irm https://free-llm.com/install.ps1 | iex`). Controler avec `free-llm status`. Echec : `free-llm doctor`.

## Phase 2 - Comptes et cles gratuits

Claude ne peut pas creer de compte. La liste des fournisseurs gratuits change souvent : toujours la lire dans `free-llm providers` (et `--all` si besoin), ne jamais la coder en dur. Points de depart possibles d'apres le README de Free-LLM, a confirmer par cette liste : Google AI Studio, Groq, OpenRouter (sans carte), puis NVIDIA, Cloudflare Workers AI (demande `--account-id`), Cohere. 2 ou 3 cles suffisent pour commencer ; plus de cles = plus de capacite.

Faire d'abord `free-llm keys` : sauter les fournisseurs deja pourvus. Puis, pour chaque fournisseur choisi par l'utilisateur :
1. Donner le lien d'inscription de `free-llm providers` et dire ce qu'il exige (e-mail, telephone, carte, selon la liste).
2. Dire ou creer la cle chez le fournisseur.
3. L'utilisateur l'ajoute lui-meme (`free-llm keys add <provider> <cle>`, avec `--account-id <id>` pour Cloudflare) ; attendre qu'il confirme.
4. Controler : `free-llm keys` puis `free-llm keys test <provider>`. Une cle refusee n'est pas gardee (sauf `--force`) : diagnostiquer, ne pas forcer.

Un seul compte par fournisseur : ne pas aider a en creer plusieurs chez le meme fournisseur pour contourner les limites (interdit par les conditions des fournisseurs et par la FAQ du routeur). Rappeler une fois que chaque offre gratuite a ses propres conditions (usage personnel, limites de debit, usage des donnees).

## Phase 3 - Service du routeur et test de chaine

1. Annoncer puis `free-llm service install` (demarrage a l'ouverture de session, Windows supporte). Controler : `free-llm status` ; `free-llm models` doit lister des modeles prets. Dashboard : `http://localhost:4000`. Sans service : `free-llm start --daemon`.
2. Test de la chaine Claude Code -> routeur, dans un terminal jetable, sans afficher la cle :
```powershell
$env:ANTHROPIC_BASE_URL='http://127.0.0.1:4000'; $h=if($env:FREE_LLM_HOME){$env:FREE_LLM_HOME}else{"$env:USERPROFILE\.free-llm"}; $env:ANTHROPIC_AUTH_TOKEN=(Get-Content "$h\config.json" -Raw | ConvertFrom-Json).api_key; claude -p "bonjour"; Remove-Item Env:ANTHROPIC_BASE_URL, Env:ANTHROPIC_AUTH_TOKEN
```
Une reponse = OK. (Le routeur lit `FREE_LLM_HOME` s'il est defini, sinon `~/.free-llm`.) (La cle du routeur `fllm-...` est aussi visible avec `free-llm config` : ne pas la relayer dans le chat.)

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

**Mise en garde a dire honnetement** : la page de depreciation de Google (developers.google.com/gemini-code-assist/docs/deprecations/code-assist-individuals, maj 2026-10-09) indique que depuis le 18 juin 2026 "Login with Google" ne sert plus les comptes individuels Google AI Pro/Ultra dans le Gemini CLI et renvoie vers l'Antigravity CLI, alors que les pages d'authentification et de quotas du Gemini CLI decrivent encore la connexion AI Pro (1 500 requetes/jour). Les sources se contredisent : le controle de l'etape 3 tranche. S'il echoue parce que la connexion est refusee : ARRETER la partie Gemini, le dire clairement a l'utilisateur, lui demander de le signaler (passer a la phase 4 bis : le runner `antigravity` d'aidp pilote l'Antigravity CLI), et ne PAS basculer sur une cle API. Continuer avec `free` et `claude` seulement : ne pas declarer `gemini` dans la phase 5, et retirer `gemini` des chaines de routage.

## Phase 4 bis - Antigravity CLI (`agy`)

Remplace le Gemini CLI quand "Login with Google" est refuse en phase 4. Jamais sur C: : l'executable portable va dans `D:\DevTools\agy\agy.exe`.

1. Si `D:\DevTools\agy\agy.exe --version` echoue : recuperer dans le manifest winget de l'Antigravity CLI (depot `microsoft/winget-pkgs`, dossier `manifests/g/Google/`, fichier `*.installer.yaml`) l'`InstallerUrl` et l'`InstallerSha256` de la version voulue. Annoncer le nom, la source et la taille, obtenir l'accord de l'utilisateur, puis telecharger dans `D:\DevTools\agy\` (pas d'installeur, pas de `winget install`).
2. Verifier : `(Get-FileHash D:\DevTools\agy\agy.exe -Algorithm SHA256).Hash` doit etre egal a `InstallerSha256` (casse ignoree). Different : supprimer le fichier et s'arreter. Ne pas ajouter au `PATH` : aidp utilise le `program` du provider.
3. L'utilisateur lance `D:\DevTools\agy\agy.exe` une fois (TUI) et se connecte avec son compte Google. La connexion est interactive : ne pas la faire a sa place.
4. `D:\DevTools\agy\agy.exe models` : noter les slugs a mettre dans `models` (la liste depend des droits du compte ; des slugs `claude-*` existent aussi ; quotas separes Gemini / Claude et GPT, voir `agy usage`).
5. Controle decisif (ce que lance aidp ; `-p=` en dernier, le prompt vient de stdin) :
```powershell
'{"event":"user","message":{"content":"bonjour"}}' | D:\DevTools\agy\agy.exe --input-format stream-json --output-format stream-json --disable-slash-commands --dangerously-skip-permissions -p=
```
Attendu : des lignes JSON, premiere = `init`, derniere = `result` avec `"status":"SUCCESS"`. Un `result` de statut `ERROR` porte le message (modele inconnu, connexion absente) ; code 2 = erreur d'arguments.
6. A dire honnetement : aidp lance toujours `agy` avec `--dangerously-skip-permissions` (autonome, aucune permission demandee), et la FAQ de Google dirait que l'enrober avec `agy -p` n'est pas supporte sur les comptes grand public. Entree de config : `providers.antigravity` avec `runner: "antigravity"`, `program: "D:\\DevTools\\agy\\agy.exe"` et `models` exemple : haiku -> `gemini-4-hydrogen-low`, sonnet -> `gemini-4-carbon-medium`, opus et fable -> `gemini-4-neon-high` (a adapter a la sortie de `agy models`) (syntaxe exacte dans `providers.md`, section Antigravity runner). Verification : `aidp agents run --provider antigravity --prompt "bonjour"`.

## Phase 4 ter - Hermes Agent (`hermes`)

Agent de Nous Research, pilote par aidp via sa CLI. Verifie avec Hermes Agent 0.23.5.

1. Installer : version Microsoft Store (`hermes` est alors sur le `PATH`, `HERMES_HOME` par defaut `%LOCALAPPDATA%\hermes`), ou script officiel `install.ps1 -NonInteractive -HermesHome <dossier> -InstallDir <dossier>\hermes-agent` (annoncer la source et obtenir l'accord de l'utilisateur avant de le telecharger ; avec le script, definir aussi la variable utilisateur `HERMES_HOME`).
2. Controle : `hermes --version`.
3. Dans `<HERMES_HOME>\config.yaml`, section `model` : `provider: custom`, `base_url: http://127.0.0.1:31415/v1` (FreeLLMAPI), `default: auto`, `key_env: FREE_LLM_KEY` (le NOM de la variable, jamais la cle), `context_length: 104857` (Hermes refuse moins de 64 000). Fusionner avec le fichier existant, copie de sauvegarde avant.
4. Controle : `hermes -z "bonjour"` doit repondre (code 0).
5. Entree de config aidp : `providers.hermes` avec `runner: "hermes"` et `models` low/medium/high/fabulous -> `auto` (syntaxe dans `providers.md`, section Hermes runner). Verification : `aidp agents run --provider hermes --prompt "bonjour"`.
6. A dire honnetement : aidp lance toujours `hermes` avec `--yolo` (autonome, aucune validation) ; un tour avec outil peut prendre plusieurs minutes via les modeles gratuits.

## Phase 5 - Config aidp

Fichier : `~/.aidp/config.json` (`C:\Users\<user>\.aidp\config.json`), peut deja contenir d'autres cles (ex. `vault`) : FUSIONNER, jamais ecraser. Entrees (syntaxe exacte dans `providers.md`, sections Claude aliases, Gemini runner, Automatic routing) :
- `providers.free` : `runner: "claude"`, `env` (`ANTHROPIC_BASE_URL` = `http://127.0.0.1:4000`), `env_from` (`ANTHROPIC_AUTH_TOKEN` -> `FREE_LLM_KEY`, le NOM d'une variable d'environnement du daemon qui porte la cle du routeur ; la cle n'est pas dans `config.json`), `models` fable/opus -> `auto:smart`, sonnet -> `auto:coding`, haiku -> `auto:fast`. Variante : `env.ANTHROPIC_AUTH_TOKEN` litteral (`$LiteralKey = $true` dans le script) ; la cle est alors en clair dans `config.json` et `config.json.bak`.
- `providers.gemini` : `runner: "gemini"`, `env` `GOOGLE_GENAI_USE_GCA: "true"`, `models` fable/opus/sonnet -> `pro`, haiku -> `flash`.
- `routing` de depart : chaine par defaut gemini, free, claude ; regle planner/reviewer -> claude, gemini, free ; opus/fable -> claude, gemini, free ; haiku -> free, gemini, claude ; `min_prompt_chars` 60000 -> gemini, claude, free.

Avant le script, mettre la cle du routeur dans l'environnement du daemon (variante `env_from` ; sans objet avec `$LiteralKey`). Annoncer, puis lancer, sans rien afficher :
```powershell
$h = if ($env:FREE_LLM_HOME) { $env:FREE_LLM_HOME } else { Join-Path $env:USERPROFILE '.free-llm' }
[Environment]::SetEnvironmentVariable('FREE_LLM_KEY', (Get-Content (Join-Path $h 'config.json') -Raw -Encoding UTF8 | ConvertFrom-Json).api_key, 'User')
```
Attention, dire honnetement : `SetEnvironmentVariable(..., 'User')` range la cle du routeur EN CLAIR dans l'environnement utilisateur Windows (registre `HKCU\Environment`), lisible par tout processus lance sous ce compte. C'est mieux que le fichier `config.json` (qui est copie en `.bak` et lu par l'API de reglages), mais ce n'est pas un coffre : la cle ne protege qu'un routeur local sur `127.0.0.1`, d'ou un risque limite. Le daemon ne voit pas la variable tant qu'il n'a pas ete REDEMARRE depuis un terminal ouvert apres cette commande. La carte "Fournisseurs et routage des modeles" de Studio (Reglages) et de aidp-desk montre ensuite `FREE_LLM_KEY` comme "definie dans le daemon" ou non : c'est le controle.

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
  env = [ordered]@{ ANTHROPIC_BASE_URL = 'http://127.0.0.1:4000' }
  env_from = [ordered]@{ ANTHROPIC_AUTH_TOKEN = 'FREE_LLM_KEY' }
  models = [ordered]@{ fable = 'auto:smart'; opus = 'auto:smart'; sonnet = 'auto:coding'; haiku = 'auto:fast' } }
if ($LiteralKey) {
  $h = if ($env:FREE_LLM_HOME) { $env:FREE_LLM_HOME } else { Join-Path $env:USERPROFILE '.free-llm' }
  $key = (Get-Content (Join-Path $h 'config.json') -Raw -Encoding UTF8 | ConvertFrom-Json).api_key
  if (-not $key) { throw "api_key introuvable dans $h\config.json" }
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

Apres l'ecriture : annoncer et redemarrer le daemon aidp (commande exacte a verifier avec `aidp --help` ; `aidp doctor` indique s'il tourne). Chaque `$Apply=$true` laisse une copie `config.json.<date>.bak` horodatee qui n'est jamais purgee : avec `$LiteralKey` elles contiennent la cle du routeur en clair. Les supprimer apres verification (`Remove-Item "$env:USERPROFILE\.aidp\config.json.*.bak"`, en gardant au plus la derniere si besoin) et, si une cle a deja ete copiee ailleurs que dans `config.json`, la regenerer. Avec `env_from`, le fichier ne contient que le nom `FREE_LLM_KEY`. Avec `$LiteralKey`, il contient la cle du routeur en clair (et sa copie `.bak`) : le garder prive. Les modifications faites ensuite par la carte Fournisseurs de Studio ou de aidp-desk sont prises en compte par le daemon sans redemarrage ; une modification a la main du fichier ne l'est qu'au redemarrage.

## Phase 6 - Verification finale

Lancer chacune, lire le resultat :
1. `aidp doctor` (check `providers` : binaire trouve, repond a `--version`).
2. `aidp agents run --provider free --prompt "bonjour"`
3. `aidp agents run --provider gemini --prompt "bonjour"` (sauf si bloque en phase 4)
   et, si la phase 4 bis a ete faite, `aidp agents run --provider antigravity --prompt "bonjour"`
4. `aidp agents route --role planner --model opus --kind stage` (regle et chaine attendues : `decisions`, claude en premier)
5. `aidp agents run --provider auto --model haiku --prompt "bonjour"`

Terminer par un tableau : lien (Claude, Free-LLM + cles, routeur/service, Gemini, config aidp, routage) / etat (fonctionne, bloque, non verifie) / prochaine action. Ne mettre "fonctionne" que pour ce dont le controle a ete lance et reussi dans cette session.

## Skills et MCP partages (~/.agents)

Apres l'installation d'un provider, lancer `aidp setup shared` (plan a blanc), lire le plan, puis `aidp setup shared --apply` : les skills de `~/.agents/skills` et les serveurs de `~/.agents/mcp.json` sont relies a Claude et Antigravity. Une fois, pour les plugins Claude (caveman, unity...) : `agy plugin import claude` (copie, ne suit pas les mises a jour). Limite : les skills de projet `<repo>/.claude/skills` ne sont pas partages.

`aidp setup shared` copie aussi `~/.agents/AGENTS.md` vers `~/.gemini/AGENTS.md` (copie generee, avec en-tete ; un fichier ecrit a la main n'est jamais ecrase) et avertit si `~/.claude/CLAUDE.md` ne contient pas `@~/.agents/AGENTS.md`.
