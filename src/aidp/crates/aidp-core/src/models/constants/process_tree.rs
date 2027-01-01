use std::time::Duration;

/// How long a waiter sleeps between two exit polls of its child.
pub const CHILD_EXIT_POLL_INTERVAL: Duration = Duration::from_millis(100);
pub const TASKKILL: &str = "taskkill";
pub const TASKKILL_FLAGS: [&str; 3] = ["/T", "/F", "/PID"];
pub const POWERSHELL: &str = "powershell";
pub const POWERSHELL_FLAGS: [&str; 3] = ["-NoProfile", "-NonInteractive", "-Command"];
pub const HIDDEN_WINDOW: u32 = 0x0800_0000;
/// Windows creation flags: detached process in a new process group.
pub const DETACHED_PROCESS_FLAGS: u32 = 0x0000_0208;
pub const TREE_UNCONFIRMED: &str = "owned process tree termination could not be confirmed";
pub const WINDOWS_DESCENDANTS: &str = r#"& { param([int]$ownedRootPid)
$ErrorActionPreference='Stop'
try {
    $all=@(Get-CimInstance Win32_Process)
    $owned=@()
    $parents=@($ownedRootPid)
    while ($parents.Count -gt 0) {
        $next=@($all | Where-Object { $parents -contains [int]$_.ParentProcessId })
        $owned += $next
        $parents=@($next | ForEach-Object { [int]$_.ProcessId })
        $all=@($all | Where-Object { $parents -notcontains [int]$_.ProcessId })
    }
    foreach ($entry in $owned) {
        $process=$null
        try {
            try { $process=[System.Diagnostics.Process]::GetProcessById([int]$entry.ProcessId) }
            catch [System.ArgumentException] { continue }
            $null=$process.SafeHandle
            if ([Math]::Abs(($process.StartTime.ToUniversalTime()-$entry.CreationDate.ToUniversalTime()).TotalMilliseconds) -gt 1) { continue }
            if (!$process.HasExited) {
                & taskkill /T /F /PID $process.Id *> $null
                if ($LASTEXITCODE -ne 0 -and !$process.HasExited) { throw 'owned descendant could not be terminated' }
                if (!$process.WaitForExit(5000)) { throw 'owned descendant exit was not confirmed' }
            }
        } finally { if ($null -ne $process) { $process.Dispose() } }
    }
    exit 0
} catch { exit 1 }
} "#;
/// The shortest pause between two exit polls of a bounded run: a quick child is not kept waiting.
pub const FIRST_EXIT_POLL: Duration = Duration::from_millis(1);
/// How long a bounded run sleeps between two exit polls, at most.
pub const BOUNDED_EXIT_POLL: Duration = Duration::from_millis(50);
/// How long a bounded run waits for its output streams once the child has ended.
pub const DRAIN_GRACE: Duration = Duration::from_secs(2);
/// Size of one read of an output stream.
pub const DRAIN_READ_BYTES: usize = 64 * 1024;
/// Most bytes kept per stream of a bounded run: the newest.
pub const MAX_CAPTURED_BYTES: usize = 8 * 1024 * 1024;
