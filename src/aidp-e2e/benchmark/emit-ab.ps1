# emit-ab.ps1 — Lot T A/B emission harness (Windows / PowerShell mirror of
# benchmark/emit-ab.sh — same three modes, same normalization, no Python
# dependency). See benchmark/README.md for the full writeup and
# benchmark/fixtures/emitted/README.md for what the checked-in goldens are
# (review aids, not a CI gate).
#
# Usage:
#   emit-ab.ps1 <templates-dir> <out-dir> [--as PLACEHOLDER]
#     Emit every template discovered under <templates-dir> (excluding
#     templates\legacy\, same as pipeline::discover), using
#     benchmark\fixtures\template-inputs.json for inputs (an id missing from
#     the fixture gets {} -- same fallback no_bare_agent_in_any_template
#     uses, which is why fragments with no fixture entry still emit).
#     Writes <out-dir>\<id>.norm.js for every discovered id, plus
#     <out-dir>\manifest.json. Raw (non-normalized) output is staged in a
#     scratch dir and discarded -- <out-dir> only ever holds deterministic
#     content, so Compare-Object / `diff -r` between two <out-dir>s is
#     meaningful.
#     --as PLACEHOLDER additionally normalizes the pipeline id itself
#     (needed to compare two DIFFERENT templates -- see --variant below).
#
#   emit-ab.ps1 --variant <id>:<input>=<value>[,<input>=<value>...] `
#               --against <path-to-reference-template> <out-dir>
#     Emit <id> (resolved through discovery under <skill-root>\templates)
#     with its fixture entry overridden by the given input=value pairs, and
#     the reference template at the given explicit path with its own
#     fixture entry (unmodified). Normalize BOTH with --as REF and print
#     their diff -- this is the mode that proves an R-DUP-1 consolidation
#     (two templates whose bodies are identical modulo input values). A
#     value is parsed as JSON when possible (so jira_keys=["SQIPI-9"] works
#     for a `kind: list` input), else kept as a raw string.
#
#   emit-ab.ps1 diff <dir-a> <dir-b>
#     Compare two directories previously produced by this script. Reads
#     manifest.json from both and REFUSES to compare (exit 3) when they
#     disagree on the aidp binary sha256 or AIDP_SKILL_ROOT -- an empty
#     diff taken with two different binaries proves nothing. Otherwise
#     diffs every *.norm.js file pairwise and exits 0 iff there is no
#     difference.
#
# Mandatory preconditions (both enforced by this script, not left to the
# caller): $env:AIDP_SKILL_ROOT must name the skill checkout under test
# explicitly (there is no default: a silent fallback to the installed skill
# would validate the wrong templates and produce a lying green), and the aidp
# binary is $env:AIDP_BIN, else the aidp on PATH. Both are recorded in
# manifest.json, so `diff` refuses to compare runs made with different ones.

$ErrorActionPreference = 'Stop'

# A legacy Windows console code page can't render this file's own em-dashes
# (used throughout its comments/usage text) or a template's UTF-8 prose --
# force UTF-8 output so `--help` and any diagnostic renders cleanly instead
# of mojibake.
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }
$OutputEncoding = [System.Text.Encoding]::UTF8

function Write-Usage {
    Get-Content -LiteralPath $PSCommandPath -TotalCount 47 | Select-Object -Skip 1 | ForEach-Object {
        $_ -replace '^# ?', ''
    }
    exit 2
}

function Fail {
    param([string]$Message, [int]$Code = 1)
    [Console]::Error.WriteLine("emit-ab: $Message")
    exit $Code
}

# ---------------------------------------------------------------------------
# Locate ourselves and the aidp binary.
# ---------------------------------------------------------------------------

$ScriptDir = Split-Path -Parent $PSCommandPath
$E2eRoot = Split-Path -Parent $ScriptDir
if (-not $env:AIDP_SKILL_ROOT) {
    Fail "set `$env:AIDP_SKILL_ROOT to the skill checkout under test (the directory holding templates\dev.yaml)"
}
$SkillRoot = (Resolve-Path -LiteralPath $env:AIDP_SKILL_ROOT).Path
if (-not (Test-Path -LiteralPath (Join-Path $SkillRoot 'templates\dev.yaml') -PathType Leaf)) {
    Fail "$SkillRoot does not look like a skill checkout (no templates\dev.yaml)"
}

function Find-AidpBinary {
    if ($env:AIDP_BIN) {
        if (-not (Test-Path -LiteralPath $env:AIDP_BIN -PathType Leaf)) {
            Fail "AIDP_BIN=$($env:AIDP_BIN) does not exist"
        }
        return (Resolve-Path -LiteralPath $env:AIDP_BIN).Path
    }
    $onPath = Get-Command aidp -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($onPath) { return $onPath.Source }
    return $null
}

$AidpBin = Find-AidpBinary
if (-not $AidpBin) {
    Fail "no aidp binary: set `$env:AIDP_BIN or put aidp on PATH (run the aidp repository's bootstrap)"
}

$HomeSkillsDir = $null
foreach ($h in @($env:USERPROFILE, $env:HOME)) {
    if ([string]::IsNullOrEmpty($h)) { continue }
    $cand = Join-Path $h '.claude\skills'
    if (Test-Path -LiteralPath $cand -PathType Container) { $HomeSkillsDir = $cand; break }
}

$env:AIDP_SKILL_ROOT = $SkillRoot
$env:AIDP_VAULT = 'off'
$FixtureDefault = Join-Path $E2eRoot 'fixtures\template-inputs.json'
$Target = if ($env:HARNESS_TARGET) { $env:HARNESS_TARGET } else { 'SQIPI-1' }
$FixturePath = if ($env:HARNESS_FIXTURE) { $env:HARNESS_FIXTURE } else { $FixtureDefault }

# ---------------------------------------------------------------------------
# aidp subprocess helper. Captures stdout/stderr into files (robust across
# Windows PowerShell 5.1 and PowerShell 7 -- native-command stderr piped
# through 2>&1 turns into ErrorRecord objects with inconsistent behaviour
# between versions; redirecting to temp files sidesteps all of that).
# ---------------------------------------------------------------------------

function ConvertTo-WindowsArg {
    # The standard MSVCRT/CommandLineToArgvW quoting algorithm (the same one
    # .NET's own ProcessStartInfo.ArgumentList and Rust's std::process::Command
    # use on Windows). Windows PowerShell 5.1's `Start-Process -ArgumentList`
    # does NOT do this for you -- passed a string array, it just space-joins
    # the elements verbatim, so a --inputs JSON blob (full of literal `"`)
    # reaches the child process with its quotes unescaped and gets split mid
    # object ("key must be a string at line 1 column 2"). This is why every
    # aidp invocation in this script is built through here.
    param([string]$Arg)
    if ($Arg -eq '') { return '""' }
    if ($Arg -notmatch '[\s"]') { return $Arg }
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append('"')
    $backslashes = 0
    foreach ($ch in $Arg.ToCharArray()) {
        if ($ch -eq '\') {
            $backslashes++
        } elseif ($ch -eq '"') {
            [void]$sb.Append('\' * ($backslashes * 2 + 1))
            [void]$sb.Append('"')
            $backslashes = 0
        } else {
            if ($backslashes -gt 0) { [void]$sb.Append('\' * $backslashes) }
            $backslashes = 0
            [void]$sb.Append($ch)
        }
    }
    if ($backslashes -gt 0) { [void]$sb.Append('\' * ($backslashes * 2)) }
    [void]$sb.Append('"')
    return $sb.ToString()
}

function Invoke-Aidp {
    param([string[]]$ArgList)
    $outFile = [System.IO.Path]::GetTempFileName()
    $errFile = [System.IO.Path]::GetTempFileName()
    $argLine = ($ArgList | ForEach-Object { ConvertTo-WindowsArg $_ }) -join ' '
    try {
        $p = Start-Process -FilePath $AidpBin -ArgumentList $argLine -NoNewWindow -Wait -PassThru `
            -RedirectStandardOutput $outFile -RedirectStandardError $errFile
        $stdout = [System.IO.File]::ReadAllText($outFile, [System.Text.Encoding]::UTF8)
        $stderr = [System.IO.File]::ReadAllText($errFile, [System.Text.Encoding]::UTF8)
        return [PSCustomObject]@{ ExitCode = $p.ExitCode; StdOut = $stdout; StdErr = $stderr }
    } finally {
        Remove-Item -LiteralPath $outFile, $errFile -ErrorAction SilentlyContinue
    }
}

function Invoke-RunInit {
    param([string]$PipelinePath, [string]$InputsJson, [string]$Ws)
    $r = Invoke-Aidp @('run', 'init', '--pipeline', $PipelinePath, '--target', $Target, '--inputs', $InputsJson, '--workspace-root', $Ws, '--no-vault')
    if ($r.ExitCode -ne 0) { Fail "run init failed for $PipelinePath`:`n$($r.StdErr)" }
    $runId = $r.StdOut.Trim()
    if (-not $runId) { Fail "run init produced no run id on stdout for $PipelinePath`nstderr:`n$($r.StdErr)" }
    return $runId
}

function Invoke-WorkflowEmit {
    param([string]$RunId, [string]$Ws, [string]$OutPath)
    $r = Invoke-Aidp @('workflow', 'emit', '--run', $RunId, '--workspace-root', $Ws, '--out', $OutPath)
    if ($r.ExitCode -ne 0) { Fail "workflow emit failed for run $RunId`:`n$($r.StdErr)" }
}

function Get-PipelineShow {
    param([string]$Id)
    $r = Invoke-Aidp @('pipeline', 'show', $Id)
    if ($r.ExitCode -ne 0) { Fail "pipeline show $Id failed:`n$($r.StdErr)" }
    return $r.StdOut | ConvertFrom-Json
}

function Get-PipelineList {
    $r = Invoke-Aidp @('pipeline', 'list', '--format', 'json-compact')
    if ($r.ExitCode -ne 0) { Fail "pipeline list failed:`n$($r.StdErr)" }
    return $r.StdOut | ConvertFrom-Json
}

# ---------------------------------------------------------------------------
# Template discovery -- mirrors pipeline::discover / pipeline::is_archived:
# every *.yaml under the root save anything below a `legacy` directory,
# keyed by its top-level `id:` (column 0, so a nested stage's own `id:`-like
# key, always indented, is never mistaken for the pipeline id).
# ---------------------------------------------------------------------------

$IdLineRegex = [regex]'^id:\s*"?([^"\s#]+)"?\s*(#.*)?$'

function Get-TemplateId {
    param([string]$Path)
    foreach ($line in [System.IO.File]::ReadAllLines($Path)) {
        $m = $IdLineRegex.Match($line)
        if ($m.Success) { return $m.Groups[1].Value }
    }
    return $null
}

function Get-DiscoveredTemplates {
    param([string]$TemplatesDir)
    $map = @{}
    Get-ChildItem -LiteralPath $TemplatesDir -Recurse -Filter '*.yaml' -File |
        Where-Object { ($_.FullName -split '[\\/]') -notcontains 'legacy' } |
        ForEach-Object {
            $id = Get-TemplateId -Path $_.FullName
            if ($id) { $map[$id] = $_.FullName }
        }
    return $map
}

function Get-Fixture {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { Fail "fixture file not found: $Path" }
    try {
        return [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
    } catch {
        Fail "fixture file is not valid JSON: $Path`: $($_.Exception.Message)"
    }
}

function Get-FixtureEntry {
    param($Fixture, [string]$Id)
    if ($Fixture.PSObject.Properties.Name -contains $Id) {
        return $Fixture.$Id
    }
    return [PSCustomObject]@{}
}

# ---------------------------------------------------------------------------
# Normalization
# ---------------------------------------------------------------------------

function Get-PrefixPattern {
    # A regex matching $Raw's path allowing an arbitrary forward-slash vs
    # JSON-escaped-backslash mix at every separator boundary. Rust's
    # PathBuf::join always inserts a *native* separator regardless of what
    # the existing string already ends with, so a single absolute path can
    # end up interleaving both styles -- e.g. on Windows,
    # home.join(".claude/skills") (see skills::default_search_paths)
    # produces `C:\Users\me\.claude/skills`: backslash up to `home` (env var
    # content), then the literal "/" baked into the hardcoded component
    # string, and back to backslash for any further .join() call. This
    # builds a per-segment regex: split $Raw on any run of / or \, then join
    # the (escaped) segments back with an alternation that accepts either a
    # literal "/" or the two-byte `\\` a single backslash separator becomes
    # once serde_json::to_string (aidp's js_str) escapes it -- every one of
    # these absolute paths is only ever embedded via js_str, never raw.
    param([string]$Raw)
    if ([string]::IsNullOrWhiteSpace($Raw)) { return $null }
    $segments = [regex]::Split($Raw.Trim(), '[\\/]+') | Where-Object { $_ -ne '' }
    if (-not $segments -or $segments.Count -eq 0) { return $null }
    $escaped = $segments | ForEach-Object { [regex]::Escape($_) }
    return ($escaped -join '(?:/|\\\\)')
}

function Set-TokenForPattern {
    param([string]$Text, [string]$Pattern, [string]$Token)
    if (-not $Pattern) { return $Text }
    $re = [regex]$Pattern
    return $re.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{ param($m) $Token })
}

$TailRegexCache = @{}

function Repair-TailSeparators {
    # Right after a placeholder token, the emitter's own .join() calls
    # always insert a native (backslash, on Windows) separator regardless of
    # which slash style the replaced prefix had -- so a single absolute path
    # can end up mixed (`WS\.aidp/pipelines\_no-ticket\RUNID\review`).
    # Collapse any JSON-escaped-backslash run right after the token to a
    # forward slash; leave every other backslash in the file (JSON `\n`/`\"`
    # escapes, prose mentioning a Windows path) untouched.
    param([string]$Text, [string]$Token)
    if (-not $TailRegexCache.ContainsKey($Token)) {
        $TailRegexCache[$Token] = [regex]([regex]::Escape($Token) + '((?:\\\\|/|[A-Za-z0-9_.\-])*)')
    }
    $re = $TailRegexCache[$Token]
    return $re.Replace($Text, [System.Text.RegularExpressions.MatchEvaluator]{
        param($m)
        $Token + ($m.Groups[1].Value -replace '\\\\', '/')
    })
}

function Set-PipelineIdPlaceholder {
    # Replace the pipeline id only at its four structural embedding sites
    # (see prompt.rs / workflow_emit.rs::assemble) -- never a blind
    # substring replace, since a pipeline id is frequently an ordinary
    # English word ("review", "audit", "discovery", "study") that also
    # appears throughout unrelated prose in the very same file.
    param([string]$Text, [string]$Id, [string]$Placeholder)
    $idr = [regex]::Escape($Id)
    $ph = $Placeholder
    $Text = [regex]::Replace($Text, "aidp-v7-$idr-RUNID", [System.Text.RegularExpressions.MatchEvaluator]{ param($m) "aidp-v7-$ph-RUNID" })
    $Text = [regex]::Replace($Text, "\u2014 $idr \(run RUNID\)", [System.Text.RegularExpressions.MatchEvaluator]{ param($m) "`u{2014} $ph (run RUNID)" })
    $Text = [regex]::Replace($Text, "``$idr`` \(run ``RUNID``\)", [System.Text.RegularExpressions.MatchEvaluator]{ param($m) "``$ph`` (run ``RUNID``)" })
    $Text = [regex]::Replace($Text, "stage of pipeline ``$idr``\.", [System.Text.RegularExpressions.MatchEvaluator]{ param($m) "stage of pipeline ``$ph``." })
    return $Text
}

function ConvertTo-NormalizedText {
    param([string]$Text, [string]$RunId, [string]$Ws, [string[]]$SkillRoots, [string]$PipelineId, [string]$Placeholder)
    if ($RunId) { $Text = $Text.Replace($RunId, 'RUNID') }
    $wsPattern = Get-PrefixPattern -Raw $Ws
    $Text = Set-TokenForPattern -Text $Text -Pattern $wsPattern -Token 'WS'
    foreach ($root in $SkillRoots) {
        $pat = Get-PrefixPattern -Raw $root
        $Text = Set-TokenForPattern -Text $Text -Pattern $pat -Token 'SKILLROOT'
    }
    $Text = Repair-TailSeparators -Text $Text -Token 'WS'
    $Text = Repair-TailSeparators -Text $Text -Token 'SKILLROOT'
    if ($PipelineId -and $Placeholder) {
        $Text = Set-PipelineIdPlaceholder -Text $Text -Id $PipelineId -Placeholder $Placeholder
    }
    return $Text
}

# ---------------------------------------------------------------------------
# Manifest
# ---------------------------------------------------------------------------

function Get-Sha256OfFile {
    param([string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Write-TextFileUtf8NoBom {
    param([string]$Path, [string]$Content)
    $enc = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($Path, $Content, $enc)
}

function Write-EmitAbManifest {
    param([string]$OutDir)
    $gitHead = ''
    try {
        $gitHead = (& git -C $SkillRoot rev-parse HEAD 2>$null).Trim()
    } catch { }
    $ids = Get-PipelineList
    if (-not $ids -or @($ids).Count -eq 0) {
        Fail 'pipeline list returned no templates under AIDP_SKILL_ROOT -- cannot read the settings.emit_effort default'
    }
    $probeId = (@($ids) | ForEach-Object { $_.id } | Sort-Object)[0]
    $show = Get-PipelineShow -Id $probeId
    $manifest = [ordered]@{
        git_head                     = $gitHead
        aidp_binary_path             = $AidpBin
        aidp_binary_sha256           = (Get-Sha256OfFile -Path $AidpBin)
        aidp_skill_root              = $SkillRoot
        settings_emit_effort_default = [bool]$show.settings.emit_effort
        emit_effort_probe_id         = $probeId
    }
    $json = $manifest | ConvertTo-Json -Depth 5
    Write-TextFileUtf8NoBom -Path (Join-Path $OutDir 'manifest.json') -Content ($json + "`n")
}

function Read-EmitAbManifest {
    param([string]$Dir)
    $p = Join-Path $Dir 'manifest.json'
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) {
        Fail "no manifest.json in $Dir -- was it produced by this harness?"
    }
    return [System.IO.File]::ReadAllText($p, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
}

# ---------------------------------------------------------------------------
# Modes
# ---------------------------------------------------------------------------

function Invoke-ModeAb {
    param([string]$TemplatesDir, [string]$OutDir, [string]$AsPlaceholder)

    $fixture = Get-Fixture -Path $FixturePath
    $tplMap = Get-DiscoveredTemplates -TemplatesDir $TemplatesDir
    if ($tplMap.Count -eq 0) { Fail "no templates discovered under $TemplatesDir" }

    $fixtureIds = @($fixture.PSObject.Properties.Name)
    $missing = $fixtureIds | Where-Object { -not $tplMap.ContainsKey($_) }
    if ($missing) {
        [Console]::Error.WriteLine("warning: fixture id(s) with no matching template under ${TemplatesDir}: " + ($missing -join ', '))
    }

    $ws = Join-Path ([System.IO.Path]::GetTempPath()) ('aidp-emit-ab-' + [System.Guid]::NewGuid().ToString('N').Substring(0, 12))
    New-Item -ItemType Directory -Path $ws -Force | Out-Null
    $emitted = 0
    try {
        foreach ($id in ($tplMap.Keys | Sort-Object)) {
            $path = $tplMap[$id]
            $inputsObj = Get-FixtureEntry -Fixture $fixture -Id $id
            $inputsJson = $inputsObj | ConvertTo-Json -Depth 20 -Compress
            $runId = Invoke-RunInit -PipelinePath $path -InputsJson $inputsJson -Ws $ws
            $rawOut = Join-Path $ws "$id.raw.js"
            Invoke-WorkflowEmit -RunId $runId -Ws $ws -OutPath $rawOut
            $text = [System.IO.File]::ReadAllText($rawOut, [System.Text.Encoding]::UTF8)
            $placeholder = if ($AsPlaceholder) { $AsPlaceholder } else { $null }
            $pidForNorm = if ($AsPlaceholder) { $id } else { $null }
            $norm = ConvertTo-NormalizedText -Text $text -RunId $runId -Ws $ws -SkillRoots @($SkillRoot, $HomeSkillsDir) -PipelineId $pidForNorm -Placeholder $placeholder
            Write-TextFileUtf8NoBom -Path (Join-Path $OutDir "$id.norm.js") -Content $norm
            $emitted++
            $note = if ($fixtureIds -contains $id) { 'fixture' } else { 'fallback {}' }
            [Console]::Error.WriteLine("emitted $id (run $runId, inputs: $note)")
        }
    } finally {
        Remove-Item -LiteralPath $ws -Recurse -Force -ErrorAction SilentlyContinue
    }

    Write-EmitAbManifest -OutDir $OutDir
    Write-Output "wrote $emitted normalized script(s) + manifest.json to $OutDir"
}

function Split-VariantSpec {
    param([string]$Spec)
    $idx = $Spec.IndexOf(':')
    if ($idx -lt 0) { Fail "--variant needs '<id>:<input>=<value>[,...]', got: $Spec" }
    $id = $Spec.Substring(0, $idx)
    $rest = $Spec.Substring($idx + 1).Trim()
    $overrides = [ordered]@{}
    if ($rest) {
        foreach ($pair in $rest -split ',') {
            $eq = $pair.IndexOf('=')
            if ($eq -lt 0) { Fail "bad --variant override '$pair' -- expected input=value" }
            $k = $pair.Substring(0, $eq)
            $v = $pair.Substring($eq + 1)
            try {
                $overrides[$k] = ($v | ConvertFrom-Json)
            } catch {
                $overrides[$k] = $v
            }
        }
    }
    return @{ Id = $id; Overrides = $overrides }
}

function Merge-InputsObject {
    param($Base, [System.Collections.IDictionary]$Overrides)
    $merged = [ordered]@{}
    if ($Base) {
        foreach ($p in $Base.PSObject.Properties) { $merged[$p.Name] = $p.Value }
    }
    foreach ($k in $Overrides.Keys) { $merged[$k] = $Overrides[$k] }
    return [PSCustomObject]$merged
}

function Invoke-ModeVariant {
    param([string]$VariantSpec, [string]$RefPath, [string]$OutDir)

    $parsed = Split-VariantSpec -Spec $VariantSpec
    $variantId = $parsed.Id
    $overrides = $parsed.Overrides

    $tplMap = Get-DiscoveredTemplates -TemplatesDir (Join-Path $SkillRoot 'templates')
    if (-not $tplMap.ContainsKey($variantId)) {
        Fail "variant id not found by discovery under $SkillRoot\templates: $variantId"
    }
    $variantPath = $tplMap[$variantId]
    if (-not (Test-Path -LiteralPath $RefPath -PathType Leaf)) { Fail "reference template not found: $RefPath" }
    $refId = Get-TemplateId -Path $RefPath
    if (-not $refId) { $refId = [System.IO.Path]::GetFileNameWithoutExtension($RefPath) }

    $fixture = Get-Fixture -Path $FixturePath
    $variantInputs = Merge-InputsObject -Base (Get-FixtureEntry -Fixture $fixture -Id $variantId) -Overrides $overrides
    $refInputs = Get-FixtureEntry -Fixture $fixture -Id $refId

    $ws = Join-Path ([System.IO.Path]::GetTempPath()) ('aidp-emit-ab-variant-' + [System.Guid]::NewGuid().ToString('N').Substring(0, 12))
    New-Item -ItemType Directory -Path $ws -Force | Out-Null
    $results = @{}
    try {
        foreach ($entry in @(
            @{ Label = 'reference'; Id = $refId; Path = $RefPath; Inputs = $refInputs },
            @{ Label = 'variant'; Id = $variantId; Path = $variantPath; Inputs = $variantInputs }
        )) {
            $inputsJson = $entry.Inputs | ConvertTo-Json -Depth 20 -Compress
            $runId = Invoke-RunInit -PipelinePath $entry.Path -InputsJson $inputsJson -Ws $ws
            $rawOut = Join-Path $ws "$($entry.Label).raw.js"
            Invoke-WorkflowEmit -RunId $runId -Ws $ws -OutPath $rawOut
            $text = [System.IO.File]::ReadAllText($rawOut, [System.Text.Encoding]::UTF8)
            $norm = ConvertTo-NormalizedText -Text $text -RunId $runId -Ws $ws -SkillRoots @($SkillRoot, $HomeSkillsDir) -PipelineId $entry.Id -Placeholder 'REF'
            $outName = "$($entry.Label)-$($entry.Id).norm.js"
            Write-TextFileUtf8NoBom -Path (Join-Path $OutDir $outName) -Content $norm
            $results[$entry.Label] = @{ Id = $entry.Id; Name = $outName; Text = $norm }
            [Console]::Error.WriteLine("emitted $($entry.Label) ($($entry.Id), run $runId)")
        }
    } finally {
        Remove-Item -LiteralPath $ws -Recurse -Force -ErrorAction SilentlyContinue
    }

    Write-EmitAbManifest -OutDir $OutDir

    $ref = $results['reference']
    $variant = $results['variant']
    $refLines = $ref.Text -split "`n"
    $variantLines = $variant.Text -split "`n"
    $diff = Compare-Object -ReferenceObject $refLines -DifferenceObject $variantLines -SyncWindow ([int]::MaxValue)
    $diffPath = Join-Path $OutDir 'diff.txt'

    if ($diff) {
        $lines = @()
        foreach ($d in $diff) {
            $marker = if ($d.SideIndicator -eq '=>') { '+' } else { '-' }
            $lines += "$marker $($d.InputObject)"
        }
        Write-TextFileUtf8NoBom -Path $diffPath -Content (($lines -join "`n") + "`n")
        $lines | ForEach-Object { Write-Output $_ }
        Write-Output ''
        Write-Output "$($diff.Count) changed line(s) -- see $diffPath"
        exit 1
    } else {
        Write-TextFileUtf8NoBom -Path $diffPath -Content ''
        Write-Output "no differences between reference:$($ref.Id) and variant:$($variant.Id) after normalization (--as REF)"
        exit 0
    }
}

function Invoke-ModeDiff {
    param([string]$DirA, [string]$DirB)
    $ma = Read-EmitAbManifest -Dir $DirA
    $mb = Read-EmitAbManifest -Dir $DirB
    $mismatches = @()
    if ($ma.aidp_binary_sha256 -ne $mb.aidp_binary_sha256) {
        $mismatches += "aidp_binary_sha256 differs: $($ma.aidp_binary_sha256) ($DirA) vs $($mb.aidp_binary_sha256) ($DirB)"
    }
    if ($ma.aidp_skill_root -ne $mb.aidp_skill_root) {
        $mismatches += "aidp_skill_root differs: $($ma.aidp_skill_root) ($DirA) vs $($mb.aidp_skill_root) ($DirB)"
    }
    if ($mismatches.Count -gt 0) {
        Fail ("refusing to compare $DirA and $DirB -- manifests disagree:`n  " + ($mismatches -join "`n  ") + "`nAn empty diff taken with two different binaries (or skill roots) proves nothing.") 3
    }

    $filesA = Get-ChildItem -LiteralPath $DirA -Filter '*.norm.js' -File | ForEach-Object { $_.Name }
    $filesB = Get-ChildItem -LiteralPath $DirB -Filter '*.norm.js' -File | ForEach-Object { $_.Name }
    $setA = [System.Collections.Generic.HashSet[string]]::new([string[]]$filesA)
    $setB = [System.Collections.Generic.HashSet[string]]::new([string[]]$filesB)

    $anyDiff = $false
    $report = @()
    foreach ($name in ($filesA | Where-Object { -not $setB.Contains($_) } | Sort-Object)) {
        $report += "only in ${DirA}: $name"; $anyDiff = $true
    }
    foreach ($name in ($filesB | Where-Object { -not $setA.Contains($_) } | Sort-Object)) {
        $report += "only in ${DirB}: $name"; $anyDiff = $true
    }
    $common = $filesA | Where-Object { $setB.Contains($_) } | Sort-Object
    foreach ($name in $common) {
        $ta = [System.IO.File]::ReadAllText((Join-Path $DirA $name), [System.Text.Encoding]::UTF8)
        $tb = [System.IO.File]::ReadAllText((Join-Path $DirB $name), [System.Text.Encoding]::UTF8)
        if ($ta -ne $tb) {
            $anyDiff = $true
            $report += "--- $name differs ---"
            $diff = Compare-Object -ReferenceObject ($ta -split "`n") -DifferenceObject ($tb -split "`n") -SyncWindow ([int]::MaxValue)
            foreach ($d in $diff) {
                $marker = if ($d.SideIndicator -eq '=>') { '+' } else { '-' }
                $report += "$marker $($d.InputObject)"
            }
        }
    }

    if ($anyDiff) {
        $report | ForEach-Object { Write-Output $_ }
        exit 1
    }
    Write-Output "no differences ($($common.Count) normalized script(s) compared, manifests agree)"
    exit 0
}

# ---------------------------------------------------------------------------
# Dispatch
# ---------------------------------------------------------------------------

if ($args.Count -lt 1) { Write-Usage }

switch ($args[0]) {
    { $_ -in @('-h', '--help') } {
        Write-Usage
    }
    'diff' {
        if ($args.Count -ne 3) { Write-Usage }
        Invoke-ModeDiff -DirA $args[1] -DirB $args[2]
    }
    '--variant' {
        if ($args.Count -ne 5 -or $args[2] -ne '--against') { Write-Usage }
        $variantSpec = $args[1]
        if (-not (Test-Path -LiteralPath $args[3] -PathType Leaf)) { Fail "reference template not found: $($args[3])" }
        $refPath = (Resolve-Path -LiteralPath $args[3]).Path
        $outDir = $args[4]
        New-Item -ItemType Directory -Path $outDir -Force | Out-Null
        $outDir = (Resolve-Path -LiteralPath $outDir).Path
        Invoke-ModeVariant -VariantSpec $variantSpec -RefPath $refPath -OutDir $outDir
    }
    default {
        if ($args.Count -lt 2 -or $args.Count -gt 4) { Write-Usage }
        $templatesDir = $args[0]
        $outDir = $args[1]
        $asPlaceholder = ''
        if ($args.Count -eq 4 -and $args[2] -eq '--as') {
            $asPlaceholder = $args[3]
        } elseif ($args.Count -ne 2) {
            Write-Usage
        }
        if (-not (Test-Path -LiteralPath $templatesDir -PathType Container)) { Fail "not a directory: $templatesDir" }
        $templatesDir = (Resolve-Path -LiteralPath $templatesDir).Path
        New-Item -ItemType Directory -Path $outDir -Force | Out-Null
        $outDir = (Resolve-Path -LiteralPath $outDir).Path
        Invoke-ModeAb -TemplatesDir $templatesDir -OutDir $outDir -AsPlaceholder $asPlaceholder
    }
}
