<#
Runs the CI on this PC instead of GitHub, for when the Actions minutes are used up.
  scripts/ci-local.ps1 on      installs the runner the first time, starts it, sends the CI to it
  scripts/ci-local.ps1 off     sends the CI back to GitHub, stops the runner
  scripts/ci-local.ps1         says where the CI runs
#>
param([ValidateSet('on', 'off', 'status')][string]$Action = 'status')

$ErrorActionPreference = 'Stop'
$Repo = 'Litybe/aidp-monorepo'
$Name = 'pc-aidp'
$Runner = 'D:\actions-runner-aidp'
# On the SSD: some Studio tests time out on the hard disk that holds D:.
$Work = 'W:\gha-work-aidp'
$Git = (Get-ItemProperty 'HKLM:\SOFTWARE\GitForWindows').InstallPath
# The PATH of Windows, not the one of the calling shell: cmd.exe finds nothing past 8191 characters.
$env:PATH = "$Git\cmd;$Git\bin;" + [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')

function Invoke-Gh {
    $out = & gh @args
    if ($LASTEXITCODE -ne 0) { throw "gh $($args[0]) $($args[1]) failed" }
    $out
}

function Get-RunnerState {
    $found = (Invoke-Gh api "repos/$Repo/actions/runners" | ConvertFrom-Json).runners | Where-Object name -EQ $Name
    if ($found) { "$($found.status) busy=$($found.busy)" } else { 'not installed' }
}

function Get-Listener {
    Get-Process Runner.Listener -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Runner\*" }
}

function Install-Runner {
    New-Item -ItemType Directory -Force $Runner, $Work | Out-Null
    Invoke-Gh release download --repo actions/runner --pattern 'actions-runner-win-x64-*.zip' --dir $Runner --clobber
    Get-ChildItem "$Runner\actions-runner-win-x64-*.zip" | ForEach-Object {
        Expand-Archive $_.FullName $Runner -Force
        Remove-Item $_.FullName
    }
    $token = Invoke-Gh api -X POST "repos/$Repo/actions/runners/registration-token" --jq .token
    & "$Runner\config.cmd" --unattended --url "https://github.com/$Repo" --token $token --name $Name --labels aidp --work $Work --replace
    if ($LASTEXITCODE -ne 0) { throw 'runner registration failed' }
}

switch ($Action) {
    'on' {
        if (-not (Test-Path "$Runner\.runner")) { Install-Runner }
        if (-not (Get-Listener)) {
            # The tests must not see the folders of the installed daemon.
            Get-ChildItem env: | Where-Object Name -Match '^(AIDP|HERMES)' | ForEach-Object { Remove-Item "env:$($_.Name)" -ErrorAction Ignore }
            Start-Process "$Runner\run.cmd" -WorkingDirectory $Runner -WindowStyle Hidden
        }
        # GitHub refuses a new session for about a minute after the runner was stopped.
        $deadline = (Get-Date).AddSeconds(180)
        while ("$(Get-RunnerState)" -notlike 'online*') {
            if ((Get-Date) -gt $deadline) { throw "the runner did not come online: see $Runner\_diag" }
            Start-Sleep 3
        }
        Invoke-Gh variable set CI_LOCAL --repo $Repo --body true
    }
    'off' {
        Invoke-Gh variable set CI_LOCAL --repo $Repo --body false
        if ("$(Get-RunnerState)" -like '*busy=true') { throw 'a job is running here: run this again once it ends to stop the runner' }
        Get-Listener | Stop-Process -Force
    }
}
$variables = Invoke-Gh variable list --repo $Repo --json 'name,value' | ConvertFrom-Json
$local = ($variables | Where-Object name -EQ 'CI_LOCAL').value -eq 'true'
Write-Output "CI: $(if ($local) { 'this PC' } else { 'GitHub' }); runner $Name`: $(Get-RunnerState)"
