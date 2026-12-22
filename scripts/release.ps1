<#
.SYNOPSIS
  Release locale de la suite AIDP (version unique = workspace src/aidp/Cargo.toml).
.PARAMETER Bump     patch|minor|major (défaut patch)
.PARAMETER DryRun   bump local + build + zip, rien de distant (pas de commit/push/PR/tag/release)
.PARAMETER SkipBuild réutilise les binaires déjà construits
#>
param(
  [ValidateSet('patch', 'minor', 'major')][string]$Bump = 'patch',
  [switch]$DryRun,
  [switch]$SkipBuild
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Repo = 'Litybe/aidp-monorepo'
$Wt = 'W:/wt/aidp/release'
$env:PATH = 'D:\Program Files\Git\cmd;' + $env:PATH

# Exécute un exe natif, échoue si code retour != 0.
function Run([string]$What, [scriptblock]$Cmd) {
  Write-Host "==> $What"
  & $Cmd
  if ($LASTEXITCODE -ne 0) { throw "Échec : $What (code $LASTEXITCODE)" }
}
# Sortie texte d'un exe natif (trim), échoue si code != 0.
function Out([string]$What, [scriptblock]$Cmd) {
  $o = & $Cmd
  if ($LASTEXITCODE -ne 0) { throw "Échec : $What (code $LASTEXITCODE)" }
  return ("$o").Trim()
}
# Remplace la 1re occurrence de $Pattern (groupes 1 et 3 conservés) par la version, sans toucher fins de ligne/encodage.
function SetVersion([string]$Path, [string]$Pattern, [string]$Version, [int]$Count = 1) {
  $t = [IO.File]::ReadAllText($Path)
  $re = [regex]$Pattern
  if (-not $re.IsMatch($t)) { throw "Version introuvable dans $Path" }
  $t = $re.Replace($t, ('${1}' + $Version + '${3}'), $Count)
  [IO.File]::WriteAllText($Path, $t, (New-Object Text.UTF8Encoding($false)))
}

# --- a. worktree de release persistant ---
if (-not (Test-Path "$Wt/.git")) {
  Run 'git fetch' { git fetch origin }
  Run 'git worktree prune' { git worktree prune }
  Run 'création du worktree de release' { git worktree add --detach $Wt origin/main }
}
Set-Location $Wt
Run 'git fetch' { git fetch origin }
Run 'checkout origin/main' { git checkout -f --detach origin/main }
$Studio = "$Wt/src/aidp-studio"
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

# --- b. version ---
$cargo = "$Wt/src/aidp/Cargo.toml"
$m = [regex]::Match([IO.File]::ReadAllText($cargo), '(?m)^version = "(\d+)\.(\d+)\.(\d+)"')
if (-not $m.Success) { throw "Version workspace introuvable dans $cargo" }
$maj, $min, $pat = 1..3 | ForEach-Object { [int]$m.Groups[$_].Value }
switch ($Bump) {
  'major' { $maj++; $min = 0; $pat = 0 }
  'minor' { $min++; $pat = 0 }
  'patch' { $pat++ }
}
$Ver = "$maj.$min.$pat"
$Tag = "v$Ver"
Write-Host "==> version $($m.Value) -> $Ver"
if (-not $DryRun -and (Out 'git tag' { git tag -l $Tag })) { throw "Le tag $Tag existe déjà" }

$toml = '(?m)^(version = ")([^"]*)(")'
$json = '(?m)^(\s*"version": ")([^"]*)(")'
SetVersion $cargo $toml $Ver
SetVersion "$Wt/src/aidp-launcher/Cargo.toml" $toml $Ver
SetVersion "$Wt/src/aidp-desk-web/src-tauri/Cargo.toml" $toml $Ver
SetVersion "$Wt/src/aidp-desk-web/src-tauri/tauri.conf.json" $json $Ver
SetVersion "$Studio/package.json" $json $Ver
SetVersion "$Studio/package-lock.json" $json $Ver 2
# Cargo.lock : rafraîchit les versions des crates locales.
foreach ($d in 'src/aidp', 'src/aidp-launcher', 'src/aidp-desk-web/src-tauri') {
  Run "cargo metadata ($d)" { cargo metadata --format-version 1 --manifest-path "$Wt/$d/Cargo.toml" | Out-Null }
}

$Branch = "release/$Tag"
if ($DryRun) {
  $Commit = Out 'git rev-parse' { git rev-parse HEAD }
} else {
  # commit local seulement : rien de distant avant build réussi. -B : relance possible.
  Run "branche $Branch" { git checkout -B $Branch }
  Run 'git add' {
    git add src/aidp/Cargo.toml src/aidp/Cargo.lock src/aidp-launcher/Cargo.toml src/aidp-launcher/Cargo.lock `
      src/aidp-desk-web/src-tauri/Cargo.toml src/aidp-desk-web/src-tauri/Cargo.lock `
      src/aidp-desk-web/src-tauri/tauri.conf.json src/aidp-studio/package.json src/aidp-studio/package-lock.json
  }
  Run 'git commit' { git commit -m "chore(release): $Tag" }
}

# --- c. build ---
$exe = @{
  aidp     = "$Wt/src/aidp/target/release/aidp.exe"
  desk     = "$Wt/src/aidp-desk-web/src-tauri/target/release/aidp-desk.exe"
  launcher = "$Wt/src/aidp-launcher/target/release/aidp-launcher.exe"
}
if (-not $SkipBuild) {
  Push-Location $Studio
  Run 'Studio tsc' { & node_modules/.bin/tsc -b }
  Run 'Studio build desk' { & node_modules/.bin/vite build --mode desk --outDir dist-desk }
  Run 'Studio build web' { & node_modules/.bin/vite build }   # web dist TOUJOURS en dernier
  Pop-Location
  Run 'aidp-cli release' { cargo build --release -p aidp-cli --manifest-path "$Wt/src/aidp/Cargo.toml" }
  Run 'desk-web release' { cargo build --release --features custom-protocol --manifest-path "$Wt/src/aidp-desk-web/src-tauri/Cargo.toml" }
  Run 'launcher release' { cargo build --release --manifest-path "$Wt/src/aidp-launcher/Cargo.toml" }
}
foreach ($p in $exe.Values) { if (-not (Test-Path $p)) { throw "Binaire manquant : $p" } }
if (-not (Test-Path "$Studio/dist/index.html")) { throw "Studio dist manquant : $Studio/dist" }

# --- c2. merge (hors DryRun, seulement après build réussi) ---
if (-not $DryRun) {
  Run 'git push' { git push -u origin $Branch }
  Run 'gh pr create' { gh pr create --repo $Repo --base main --head $Branch --title "chore(release): $Tag" --body "Bump de version $Ver." }
  Run 'gh pr merge' { gh pr merge $Branch --repo $Repo --merge }
  Run 'git fetch' { git fetch origin }
  Run 'checkout origin/main' { git checkout -f --detach origin/main }
  # manifest.commit = sha du commit de merge sur main (le tag pointe dessus).
  $Commit = Out 'git rev-parse origin/main' { git rev-parse origin/main }
}

# --- d. paquet ---
$Out = "$Wt/out"
$Stage = "$Out/stage"
if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
New-Item -ItemType Directory -Force "$Stage/bin", "$Stage/studio" | Out-Null
Copy-Item $exe.aidp "$Stage/bin/aidp.exe"
Copy-Item $exe.desk "$Stage/bin/aidp-desk.exe"
Copy-Item $exe.launcher "$Stage/bin/aidp-launcher.exe"
Copy-Item "$Studio/dist" "$Stage/studio/dist" -Recurse

$root = (Resolve-Path $Stage).Path.TrimEnd('\')
$files = Get-ChildItem $Stage -Recurse -File | Sort-Object FullName | ForEach-Object {
  [ordered]@{
    path   = $_.FullName.Substring($root.Length + 1).Replace('\', '/')
    sha256 = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
    size   = $_.Length
  }
}
$manifest = "$Out/manifest.json"
$manifestJson = [ordered]@{ version = $Ver; commit = $Commit; files = @($files) } | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText($manifest, $manifestJson, (New-Object Text.UTF8Encoding($false)))
Copy-Item $manifest "$Stage/manifest.json"

$Zip = "$Out/aidp-suite-$Tag-windows-x64.zip"
if (Test-Path $Zip) { Remove-Item $Zip }
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$z = [IO.Compression.ZipFile]::Open($Zip, 'Create')
try {
  foreach ($f in Get-ChildItem $Stage -Recurse -File) {
    $name = $f.FullName.Substring($root.Length + 1).Replace('\', '/')
    [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($z, $f.FullName, $name)
  }
} finally { $z.Dispose() }
Write-Host "==> paquet : $Zip"

# --- e. publication ---
if ($DryRun) {
  Write-Host "DryRun terminé : $Zip"
  return
}
Run "tag $Tag" { git tag -a $Tag $Commit -m "AIDP $Tag" }
Run 'push du tag' { git push origin $Tag }
Run 'gh release create' { gh release create $Tag $Zip $manifest --repo $Repo --title $Tag --generate-notes --target $Commit }
Write-Host ("Release : " + (Out 'gh release view' { gh release view $Tag --repo $Repo --json url --jq .url }))
