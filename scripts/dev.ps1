<#
.SYNOPSIS
  Instance de dev AIDP isolée (daemon :3002 + Vite HMR :5174 + Desk dev, CDP :9222) pour un worktree.
.PARAMETER Name   worktree W:/wt/aidp-dev/NOM (créé depuis origin/main sur dev/NOM s'il n'existe pas)
.PARAMETER Path   worktree déjà existant (alternative à -Name)
.PARAMETER Stop   arrête les processus de l'instance (ceux de .aidp-dev/dev.json seulement)
.PARAMETER Status état des processus et des ports
.PARAMETER Smoke  lance scripts/smoke.mjs sur l'instance en cours (captures dans .aidp-dev/smoke, résumé JSON sur stdout)
.PARAMETER DaemonPort  port du daemon (3002) ; VitePort (5174) ; CdpPort (9222). Enregistrés dans dev.json : -Status et -Smoke reprennent ceux de l'instance en cours.
#>
param(
  [string]$Name,
  [string]$Path,
  [switch]$Stop,
  [switch]$Status,
  [switch]$Smoke,
  [int]$DaemonPort = 3002,
  [int]$VitePort = 5174,
  [int]$CdpPort = 9222
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Repo = Split-Path -Parent $PSScriptRoot
$Root = 'W:/wt/aidp-dev'
$GitCmd = 'D:\Program Files\Git\cmd'
$Ports = [ordered]@{ daemon = $DaemonPort; vite = $VitePort; cdp = $CdpPort }
$env:PATH = "$GitCmd;" + $env:PATH

function Run([string]$What, [scriptblock]$Cmd) {
  Write-Host "==> $What"
  & $Cmd
  if ($LASTEXITCODE -ne 0) { throw "Échec : $What (code $LASTEXITCODE)" }
}
function Listening([int]$Port) {
  return [bool](Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue)
}
function WaitFor([string]$What, [scriptblock]$Ready, [int]$Seconds) {
  $end = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $end) {
    if (& $Ready) { return }
    Start-Sleep -Milliseconds 500
  }
  throw "Délai dépassé : $What ($Seconds s)"
}
# Vrai si le PID est un processus de CE worktree (exe sous le worktree, ou node lancé depuis lui).
function OwnedBy([int]$ProcId, [string]$Wt) {
  $p = Get-CimInstance Win32_Process -Filter "ProcessId=$ProcId" -ErrorAction SilentlyContinue
  if (-not $p) { return $false }
  $wtNorm = $Wt.TrimEnd('\', '/').Replace('/', '\')
  if ($p.ExecutablePath -and $p.ExecutablePath.StartsWith($wtNorm, [StringComparison]::OrdinalIgnoreCase)) { return $true }
  return ($p.Name -ieq 'node.exe' -and $p.CommandLine -and $p.CommandLine.Replace('/', '\').IndexOf($wtNorm, [StringComparison]::OrdinalIgnoreCase) -ge 0)
}

# --- Résolution du worktree ---
if ($Path) { $Wt = (Resolve-Path -LiteralPath $Path).Path; $Name = Split-Path -Leaf $Wt }
elseif ($Name) {
  if ($Name -notmatch '^[A-Za-z0-9._-]+$') { throw "Nom invalide : $Name" }
  $Wt = Join-Path $Root $Name
}
else { throw 'Donner -Name NOM ou -Path CHEMIN.' }
$Wt = $Wt.TrimEnd('\', '/')
$DevDir = Join-Path $Wt '.aidp-dev'
$InfoFile = Join-Path $DevDir 'dev.json'

function ReadInfo { if (Test-Path -LiteralPath $InfoFile) { return Get-Content -LiteralPath $InfoFile -Raw | ConvertFrom-Json } return $null }
function Alive($info) {
  $alive = @{}
  foreach ($k in 'daemon', 'vite', 'desk') {
    $id = $info.pids.$k
    $alive[$k] = [bool]($id -and (Get-Process -Id $id -ErrorAction SilentlyContinue) -and (OwnedBy $id $Wt))
  }
  return $alive
}

if ($Status) {
  $info = ReadInfo
  if (-not $info) { Write-Host "Aucune instance dev pour $Wt"; exit 0 }
  if ($info.ports) { $Ports = [ordered]@{ daemon = $info.ports.daemon; vite = $info.ports.vite; cdp = $info.ports.cdp } }
  $alive = Alive $info
  Write-Host "Instance '$($info.name)' ($($info.branch)) — $($info.path)"
  foreach ($k in 'daemon', 'vite', 'desk') { Write-Host ("  {0,-7} pid {1,-7} {2}" -f $k, $info.pids.$k, $(if ($alive[$k]) { 'actif' } else { 'arrêté' })) }
  foreach ($k in $Ports.Keys) { Write-Host ("  port {0,-6} {1} {2}" -f $k, $Ports[$k], $(if (Listening $Ports[$k]) { 'écoute' } else { 'libre' })) }
  exit 0
}

if ($Smoke) {
  $info = ReadInfo
  if (-not $info) { throw "Aucune instance dev pour $Wt : lancer d'abord dev.ps1 sans option." }
  & node (Join-Path $PSScriptRoot 'smoke.mjs') --port $(if ($info.ports) { $info.ports.cdp } else { $Ports.cdp }) --out (Join-Path $DevDir 'smoke')
  exit $LASTEXITCODE
}

if ($Stop) {
  $info = ReadInfo
  if (-not $info) { Write-Host "Aucune instance dev pour $Wt"; exit 0 }
  foreach ($k in 'desk', 'vite', 'daemon') {
    $id = $info.pids.$k
    if ($id -and (Get-Process -Id $id -ErrorAction SilentlyContinue)) {
      if (OwnedBy $id $Wt) { & taskkill /PID $id /T /F | Out-Null; Write-Host "arrêté : $k (pid $id)" }
      else { Write-Host "ignoré : $k pid $id n'appartient pas à $Wt" }
    }
  }
  Remove-Item -LiteralPath $InfoFile -Force
  exit 0
}

# --- Démarrage ---
$busy = @($Ports.Keys | Where-Object { Listening $Ports[$_] } | ForEach-Object { "$_ ($($Ports[$_]))" })
if ($busy.Count) {
  $info = ReadInfo
  if ($info) { throw "Une instance dev tourne déjà ($($info.path)) ; ports occupés : $($busy -join ', '). Lancer -Stop d'abord." }
  throw "Ports déjà occupés : $($busy -join ', '). Libérer ces ports (aucune instance dev connue pour $Wt)."
}

if (-not (Test-Path -LiteralPath (Join-Path $Wt '.git'))) {
  if ($Path) { throw "$Wt n'est pas un worktree git." }
  Run 'fetch origin main' { git -C $Repo fetch origin main }
  git -C $Repo rev-parse --verify --quiet "dev/$Name" *> $null
  if ($LASTEXITCODE -eq 0) { Run "worktree $Wt (dev/$Name)" { git -C $Repo worktree add $Wt "dev/$Name" } }
  else { Run "worktree $Wt (dev/$Name depuis origin/main)" { git -C $Repo worktree add -b "dev/$Name" $Wt origin/main } }
}
$Branch = (git -C $Wt rev-parse --abbrev-ref HEAD).Trim()
$Aidp = Join-Path $Wt 'src\aidp'
$Studio = Join-Path $Wt 'src\aidp-studio'
$DeskDir = Join-Path $Wt 'src\aidp-desk-web\src-tauri'
New-Item -ItemType Directory -Force -Path (Join-Path $DevDir 'state') | Out-Null

$Modules = Join-Path $Studio 'node_modules'
$Stamp = Join-Path $Modules '.package-lock.hash'
$item = Get-Item -LiteralPath $Modules -Force -ErrorAction SilentlyContinue
if ($item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
  Write-Host '==> suppression jonction node_modules Studio'
  [IO.Directory]::Delete($item.FullName)
}
$lockHash = (Get-FileHash -LiteralPath (Join-Path $Studio 'package-lock.json') -Algorithm SHA256).Hash
$installedHash = if (Test-Path -LiteralPath $Stamp) { [IO.File]::ReadAllText($Stamp).Trim() } else { '' }
if ($installedHash -ne $lockHash) {
  Push-Location $Studio
  try { Run 'npm ci Studio' { npm ci --no-audit --no-fund } } finally { Pop-Location }
  [IO.File]::WriteAllText($Stamp, $lockHash)
}
# tauri-build exige que frontendDist existe, même en debug (le Desk dev charge l'URL Vite).
$Dist = Join-Path $Studio 'dist-desk'
if (-not (Test-Path -LiteralPath $Dist)) {
  New-Item -ItemType Directory -Force -Path $Dist | Out-Null
  Set-Content -LiteralPath (Join-Path $Dist 'index.html') -Value '<!doctype html><title>AIDP Desk dev</title>'
}

# Builds debug incrémentaux.
Push-Location $Aidp
try { Run 'cargo build -p aidp-cli (debug)' { cargo build -p aidp-cli } } finally { Pop-Location }
$env:TAURI_CONFIG = '{"identifier":"dev.aidp.desk.dev"}'
Push-Location $DeskDir
try { Run 'cargo build desk-web (debug, identifiant dev.aidp.desk.dev)' { cargo build } } finally { Pop-Location; Remove-Item Env:TAURI_CONFIG }

$state = Join-Path $DevDir 'state'
$AidpExe = Join-Path $Aidp 'target\debug\aidp.exe'
$DeskExe = Join-Path $DeskDir 'target\debug\aidp-desk.exe'
$Node = (Get-Command node).Source
$daemonUrl = "http://127.0.0.1:$($Ports.daemon)"
$viteUrl = "http://127.0.0.1:$($Ports.vite)"
$pids = [ordered]@{ daemon = 0; vite = 0; desk = 0 }

try {
  # Daemon isolé : AIDP_VAULT=off + --no-vault = dispatcher inerte (aucun ticket prod lancé).
  $env:AIDP_VAULT = 'off'
  $env:AIDP_GATEWAY_DIR = $state
  $env:AIDP_WORKTREE_ROOT = Join-Path $DevDir 'worktrees'
  $env:AIDP_ALLOWED_ORIGINS = $viteUrl
  Write-Host "==> daemon $daemonUrl"
  $d = Start-Process -FilePath $AidpExe -PassThru -WindowStyle Hidden -WorkingDirectory $Wt `
    -ArgumentList '--no-vault', 'gateway', 'serve', '--port', $Ports.daemon, '--state-dir', "`"$state`"" `
    -RedirectStandardOutput (Join-Path $DevDir 'daemon.out.log') -RedirectStandardError (Join-Path $DevDir 'daemon.err.log')
  $pids.daemon = $d.Id
  Remove-Item Env:AIDP_VAULT, Env:AIDP_GATEWAY_DIR, Env:AIDP_WORKTREE_ROOT, Env:AIDP_ALLOWED_ORIGINS
  WaitFor 'daemon /api/health' {
    if ($d.HasExited) { throw "Le daemon s'est arrêté (voir $DevDir\daemon.err.log)" }
    try { (Invoke-WebRequest -UseBasicParsing "$daemonUrl/api/health" -TimeoutSec 2).StatusCode -lt 500 } catch { $false }
  } 90

  # Vite HMR, proxy /api vers le daemon dev.
  $env:AIDP_GATEWAY_URL = $daemonUrl
  $env:AIDP_STUDIO_PORT = "$($Ports.vite)"
  Write-Host "==> Vite $viteUrl"
  $v = Start-Process -FilePath $Node -PassThru -WindowStyle Hidden -WorkingDirectory $Studio `
    -ArgumentList "`"$(Join-Path $Modules 'vite\bin\vite.js')`"", '--port', $Ports.vite, '--strictPort', '--host', '127.0.0.1' `
    -RedirectStandardOutput (Join-Path $DevDir 'vite.out.log') -RedirectStandardError (Join-Path $DevDir 'vite.err.log')
  $pids.vite = $v.Id
  Remove-Item Env:AIDP_GATEWAY_URL, Env:AIDP_STUDIO_PORT
  WaitFor 'Vite' {
    if ($v.HasExited) { throw "Vite s'est arrêté (voir $DevDir\vite.err.log)" }
    try { (Invoke-WebRequest -UseBasicParsing $viteUrl -TimeoutSec 2).StatusCode -eq 200 } catch { $false }
  } 90

  # Desk dev : exe debug du worktree, charge l'UI Vite, CDP pour les agents.
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$($Ports.cdp)"
  Write-Host "==> Desk dev (CDP $($Ports.cdp))"
  $k = Start-Process -FilePath $DeskExe -PassThru -WorkingDirectory $Wt -ArgumentList '--url', $viteUrl
  $pids.desk = $k.Id
  Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
  WaitFor 'CDP' {
    if ($k.HasExited) { throw 'Le Desk dev s''est arrêté (identifiant dev.aidp.desk.dev déjà lancé ?)' }
    try { (Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:$($Ports.cdp)/json/version" -TimeoutSec 2).StatusCode -eq 200 } catch { $false }
  } 60
}
catch {
  foreach ($id in $pids.Values) { if ($id -and (OwnedBy $id $Wt)) { & taskkill /PID $id /T /F | Out-Null } }
  throw
}

[ordered]@{ name = $Name; path = $Wt; branch = $Branch; pids = $pids; ports = $Ports } |
  ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $InfoFile -Encoding UTF8
Write-Host "Instance dev '$Name' prête : Studio $viteUrl, daemon $daemonUrl, CDP http://127.0.0.1:$($Ports.cdp)"
