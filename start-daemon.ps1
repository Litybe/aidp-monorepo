# Démarre le daemon aidp et le front aidp-studio.
#   PC        : http://127.0.0.1:3001/
#   téléphone : http://<ip du PC>:3001/ (même réseau local), jeton dans D:\AIDP\gateway\ui-token.txt
# Usage : powershell -NoProfile -ExecutionPolicy Bypass -File D:\AIDP\start-daemon.ps1 [-LocalOnly]
param([switch]$LocalOnly)

$root = if ($env:AIDP_ROOT) { $env:AIDP_ROOT } else { 'D:\AIDP' }
# Une variable d'environnement déjà définie l'emporte sur la valeur par défaut ; chaque chemin effectif est affiché.
function Set-Effective([string]$Name, [string]$Default) {
    $source = '(env)'
    if (-not [Environment]::GetEnvironmentVariable($Name)) {
        [Environment]::SetEnvironmentVariable($Name, $Default)
        $source = '(default)'
    }
    Write-Host "$Name = $([Environment]::GetEnvironmentVariable($Name)) $source"
}
Set-Effective 'AIDP_GATEWAY_DIR' (Join-Path $root 'gateway')
Set-Effective 'AIDP_SKILL_ROOT' (Join-Path $root 'skill')
Set-Effective 'AIDP_VAULT' (Join-Path $root 'Vault')
Set-Effective 'AIDP_SOURCE_ROOT' (Join-Path $root 'src\aidp')
Set-Effective 'AIDP_ALLOWED_ROOTS' "D:\CLAUDE_UNITY\mixandjam-celestemovement;$($env:AIDP_VAULT);C:\UNITY_PROJECT\PixelHood;C:\UNITY_PROJECT\PixelHood_lane_dev;C:\UNITY_PROJECT\PixelHood_lane_bug"
$binDir = if ($env:AIDP_INSTALL_DIR) { $env:AIDP_INSTALL_DIR } else { Join-Path $root 'bin' }
$aidpExe = Join-Path $binDir 'aidp.exe'
Write-Host "aidp.exe = $aidpExe $(if ($env:AIDP_INSTALL_DIR) { '(env)' } else { '(default)' })"

$gatewayDir = $env:AIDP_GATEWAY_DIR
$pidFile = Join-Path $gatewayDir 'daemon.pid'
$old = Get-Content $pidFile -TotalCount 1 -ErrorAction SilentlyContinue
if ($old -and (Get-Process -Id ([int]$old) -ErrorAction SilentlyContinue)) { "daemon déjà lancé (PID $old)"; exit 0 }

$serveArgs = @('gateway', 'serve', '--ui-dir', (Join-Path $root 'src\aidp-studio\dist'))
if (-not $LocalOnly) {
    $tokenFile = Join-Path $gatewayDir 'ui-token.txt'
    if (-not (Test-Path $tokenFile)) {
        $bytes = New-Object byte[] 32
        [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
        $token = -join ($bytes | ForEach-Object { $_.ToString('x2') })
        [IO.File]::WriteAllText($tokenFile, $token)
    }
    $env:AIDP_UI_TOKEN = (Get-Content $tokenFile -Raw).Trim()
    $serveArgs += @('--bind', '0.0.0.0')
    # Origine de la WebView de l'app Android (src/aidp-android).
    if (-not $env:AIDP_ALLOWED_ORIGINS) { $env:AIDP_ALLOWED_ORIGINS = 'http://tauri.localhost' }
}

$p = Start-Process -PassThru -WindowStyle Hidden -FilePath $aidpExe -ArgumentList $serveArgs `
  -RedirectStandardError (Join-Path $gatewayDir 'daemon.err.log') -RedirectStandardOutput (Join-Path $gatewayDir 'daemon.out.log')
$p.Id | Out-File -Encoding ascii $pidFile
"daemon lancé (PID $($p.Id)) : http://127.0.0.1:3001/"
if (-not $LocalOnly) {
    $ip = (Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
        Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' -and $_.PrefixOrigin -ne 'WellKnown' } |
        Select-Object -First 1).IPAddress
    if ($ip) { "téléphone : http://${ip}:3001/ (jeton : $tokenFile)" }
}
