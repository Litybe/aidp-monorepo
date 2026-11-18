# Démarre le daemon aidp et le front aidp-studio.
#   PC        : http://127.0.0.1:3001/
#   téléphone : http://<ip du PC>:3001/ (même réseau local), jeton dans D:\AIDP\gateway\ui-token.txt
# Usage : powershell -NoProfile -ExecutionPolicy Bypass -File D:\AIDP\start-daemon.ps1 [-LocalOnly]
param([switch]$LocalOnly)

$env:AIDP_GATEWAY_DIR = 'D:\AIDP\gateway'
$env:AIDP_SKILL_ROOT = 'D:\AIDP\skill'
$env:AIDP_VAULT = 'D:\AIDP\Vault'
$env:AIDP_SOURCE_ROOT = 'D:\AIDP\src\aidp'
$env:AIDP_ALLOWED_ROOTS = 'D:\CLAUDE_UNITY\mixandjam-celestemovement;D:\AIDP\Vault;C:\UNITY_PROJECT\PixelHood;C:\UNITY_PROJECT\PixelHood_lane_dev;C:\UNITY_PROJECT\PixelHood_lane_bug'

$pidFile = 'D:\AIDP\gateway\daemon.pid'
$old = Get-Content $pidFile -TotalCount 1 -ErrorAction SilentlyContinue
if ($old -and (Get-Process -Id ([int]$old) -ErrorAction SilentlyContinue)) { "daemon déjà lancé (PID $old)"; exit 0 }

$serveArgs = @('gateway', 'serve', '--ui-dir', 'D:\AIDP\src\aidp-studio\dist')
if (-not $LocalOnly) {
    $tokenFile = 'D:\AIDP\gateway\ui-token.txt'
    if (-not (Test-Path $tokenFile)) {
        $bytes = New-Object byte[] 32
        [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
        $token = -join ($bytes | ForEach-Object { $_.ToString('x2') })
        [IO.File]::WriteAllText($tokenFile, $token)
    }
    $env:AIDP_UI_TOKEN = (Get-Content $tokenFile -Raw).Trim()
    $serveArgs += @('--bind', '0.0.0.0')
}

$p = Start-Process -PassThru -WindowStyle Hidden -FilePath 'D:\AIDP\bin\aidp.exe' -ArgumentList $serveArgs `
  -RedirectStandardError 'D:\AIDP\gateway\daemon.err.log' -RedirectStandardOutput 'D:\AIDP\gateway\daemon.out.log'
$p.Id | Out-File -Encoding ascii $pidFile
"daemon lancé (PID $($p.Id)) : http://127.0.0.1:3001/"
if (-not $LocalOnly) {
    $ip = (Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
        Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' -and $_.PrefixOrigin -ne 'WellKnown' } |
        Select-Object -First 1).IPAddress
    if ($ip) { "téléphone : http://${ip}:3001/ (jeton : D:\AIDP\gateway\ui-token.txt)" }
}
