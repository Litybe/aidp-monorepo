//! Native process handles: the only module that talks to the OS about processes.
//!
//! Windows builds use Win32 (`windows-sys`); other platforms use a pid based
//! fallback so the crate still builds and its tests run on Linux.

use std::time::Duration;

/// Result of waiting on a process handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum WaitResult {
    /// The process has exited.
    Exited,
    /// Still running after the timeout.
    #[cfg_attr(not(windows), allow(dead_code))]
    TimedOut,
    /// The wait itself failed (`WAIT_FAILED`, abandoned, ...): the state is unknown. Never
    /// treat it as "alive" in a loop: callers log it once and stop waiting.
    Failed(u32),
}

#[cfg_attr(not(windows), allow(dead_code))]
const WAIT_OBJECT_0: u32 = 0;
#[cfg_attr(not(windows), allow(dead_code))]
const WAIT_TIMEOUT: u32 = 258;

/// Maps a `WaitForSingleObject` return value (`last_error` is read only on failure).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn classify_wait(ret: u32, last_error: impl FnOnce() -> u32) -> WaitResult {
    match ret {
        WAIT_OBJECT_0 => WaitResult::Exited,
        WAIT_TIMEOUT => WaitResult::TimedOut,
        // WAIT_FAILED (0xFFFFFFFF), WAIT_ABANDONED (0x80) or anything unexpected.
        _ => WaitResult::Failed(last_error()),
    }
}

/// Result of `ProcHandle::wait_input_idle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleResult {
    Idle,
    #[cfg_attr(not(windows), allow(dead_code))]
    TimedOut,
    Unknown,
}

/// Why `OpenProcess` / `open` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenFailure {
    /// No process has this pid (the pid file is stale).
    NoSuchProcess,
    /// Anything else (access denied for an elevated process, ...): the process may well
    /// exist, so it must not be considered stopped.
    Other,
}

/// Classifies an OS error code of a failed open. `gone_code` is the code meaning "no such
/// process" on the platform (`ERROR_INVALID_PARAMETER` = 87 on Windows, `ESRCH` = 3 on Linux).
pub fn classify_open_error(code: Option<i32>, gone_code: i32) -> OpenFailure {
    if code == Some(gone_code) {
        OpenFailure::NoSuchProcess
    } else {
        OpenFailure::Other
    }
}

/// Classification of an `io::Error` returned by `ProcHandle::open`.
pub fn open_failure(e: &std::io::Error) -> OpenFailure {
    classify_open_error(e.raw_os_error(), sys::NO_SUCH_PROCESS)
}

/// Result of a hard kill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminateResult {
    /// `TerminateProcess` (or `kill`) succeeded.
    Done,
    /// The process is already gone (or is no longer the one we were attached to).
    Gone,
    /// We may not terminate it (access denied: elevated process, other integrity level).
    Denied,
    /// The identity of the process could not be established (no creation time known and the
    /// image path unreadable or different from the one seen at attach): nothing was killed, a
    /// recycled pid must never be hit.
    Unverified,
    /// The root is dead but a descendant outlived `TREE_GONE_BOUND`.
    Survivors,
    /// Any other OS error (code).
    Failed(u32),
}

/// Windows also answers "access denied" for a process that has already exited: that one is gone.
pub fn classify_refused_kill(
    result: TerminateResult,
    exited: impl FnOnce() -> bool,
) -> TerminateResult {
    if result == TerminateResult::Denied && exited() {
        TerminateResult::Gone
    } else {
        result
    }
}

/// Whether a lazily re-opened process is still the one the handle was created for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identity {
    Same,
    /// Positively another process (the pid was recycled).
    Different,
    /// Cannot tell.
    Unknown,
}

/// Pid-reuse guard before a terminate. With a creation time known at open it must equal the
/// live one. Without (re-attach of an old-style pid file), the image path seen at open must
/// equal the live image path. Anything missing is `Unknown`, never `Same`. Pure.
pub fn check_identity(
    created: Option<u64>,
    live_created: Option<u64>,
    image: Option<&str>,
    live_image: Option<&str>,
) -> Identity {
    match (created, live_created, image, live_image) {
        (Some(c), Some(l), _, _) => {
            if c == l {
                Identity::Same
            } else {
                Identity::Different
            }
        }
        (Some(_), None, _, _) => Identity::Unknown,
        (None, _, Some(a), Some(b)) => {
            if crate::pidfile::norm(a) == crate::pidfile::norm(b) {
                Identity::Same
            } else {
                Identity::Different
            }
        }
        (None, _, _, _) => Identity::Unknown,
    }
}

/// Classifies the OS error of opening a process for termination. `denied` / `gone` are the
/// platform codes (`ERROR_ACCESS_DENIED` = 5 / `ERROR_INVALID_PARAMETER` = 87 on Windows).
pub fn classify_terminate_open(code: Option<i32>, denied: i32, gone: i32) -> TerminateResult {
    match code {
        Some(c) if c == denied => TerminateResult::Denied,
        Some(c) if c == gone => TerminateResult::Gone,
        Some(c) => TerminateResult::Failed(c as u32),
        None => TerminateResult::Failed(0),
    }
}

/// How long a killed tree gets to disappear entirely (every descendant gone).
const TREE_GONE_BOUND: Duration = Duration::from_secs(10);

/// Pids below `root` in a `(pid, parent pid)` table; a "child" created before its parent is dropped,
/// its parent pid being a recycled one. Pure; cycle safe.
pub fn tree_of(root: u32, pairs: &[(u32, u32)], created: impl Fn(u32) -> Option<u64>) -> Vec<u32> {
    let mut found: Vec<u32> = Vec::new();
    let mut frontier = vec![(root, created(root))];
    while let Some((parent, parent_born)) = frontier.pop() {
        for &(pid, ppid) in pairs {
            if ppid != parent || pid == root || found.contains(&pid) {
                continue;
            }
            let born = created(pid);
            if born
                .zip(parent_born)
                .is_some_and(|(child, parent)| child < parent)
            {
                continue;
            }
            found.push(pid);
            frontier.push((pid, born.or(parent_born)));
        }
    }
    found
}

/// Descendants (children, grandchildren, ...) of a live process.
pub fn descendants(pid: u32) -> Vec<u32> {
    tree_of(pid, &sys::process_pairs(), |pid| {
        sys::open(pid, false)
            .ok()
            .and_then(|handle| sys::creation_time(&handle, pid))
    })
}

/// True when no process has this pid any more.
pub fn pid_gone(pid: u32) -> bool {
    match sys::open(pid, false) {
        Ok(h) => sys::wait(&h, pid, Some(Duration::ZERO)) == WaitResult::Exited,
        Err(e) => open_failure(&e) == OpenFailure::NoSuchProcess,
    }
}

/// Owned reference to a running process, closed on drop. Dropping it never
/// stops the process.
///
/// Rights: a handle opened by `open` (re-attach) has only what waiting and identity checks
/// need, so a daemon running elevated or at another integrity level can still be monitored.
/// Terminating needs `PROCESS_TERMINATE`, requested lazily by `terminate_group` and kept;
/// the handle opened by `open_spawned` (we are the parent) already has every right.
pub struct ProcHandle {
    pid: u32,
    inner: sys::Inner,
    /// True when `inner` already carries the terminate right (spawn path).
    can_terminate: bool,
    /// Creation time at open: identifies the process when the terminate handle is opened later.
    created: Option<u64>,
    /// Image path at open: identifies the process when no creation time is known.
    image: Option<String>,
    /// Handle with the terminate right, opened on first need.
    killer: std::sync::Mutex<Option<sys::Inner>>,
}

impl ProcHandle {
    /// Re-attach: opens a handle with the MINIMAL rights, `SYNCHRONIZE` (wait) and
    /// `PROCESS_QUERY_LIMITED_INFORMATION` (creation time, image path). `OpenProcess` with
    /// these succeeds for an elevated process too. Termination rights come later, lazily.
    pub fn open(pid: u32) -> std::io::Result<Self> {
        Self::make(pid, sys::open(pid, false)?, false)
    }

    /// Spawn path: opens the process we just created with every right the launcher needs:
    /// minimal ones, `PROCESS_TERMINATE`, `PROCESS_SET_QUOTA` (required by
    /// `AssignProcessToJobObject`) and `PROCESS_QUERY_INFORMATION` (see `wait_input_idle`).
    /// We created the process as the same user, so these cannot be denied.
    pub fn open_spawned(pid: u32) -> std::io::Result<Self> {
        Self::make(pid, sys::open(pid, true)?, true)
    }

    fn make(pid: u32, inner: sys::Inner, can_terminate: bool) -> std::io::Result<Self> {
        let created = sys::creation_time(&inner, pid);
        let image = sys::image_path(&inner, pid);
        Ok(Self {
            pid,
            inner,
            can_terminate,
            created,
            image,
            killer: std::sync::Mutex::new(None),
        })
    }

    /// Process id.
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Process creation time (Windows FILETIME ticks, or clock ticks since
    /// boot on Linux). Identifies a process across PID reuse.
    pub fn creation_time(&self) -> Option<u64> {
        sys::creation_time(&self.inner, self.pid)
    }

    /// Full image path of the process, if the OS gives it.
    pub fn image_path(&self) -> Option<String> {
        sys::image_path(&self.inner, self.pid)
    }

    /// True unless the process is known to have exited (a failed wait counts as alive: the
    /// pid file must not be deleted on an unknown state). No process creation, no disk.
    pub fn is_alive(&self) -> bool {
        self.wait(Some(Duration::ZERO)) != WaitResult::Exited
    }

    /// Waits until the process has no pending input (a GUI process finished starting), at
    /// most `timeout`. Only meaningful on a spawned handle (`open_spawned`): the documentation
    /// of `WaitForInputIdle` does not list the required access right; we request
    /// `SYNCHRONIZE | PROCESS_QUERY_INFORMATION` there, the combination the API is known to
    /// work with. On a re-attached handle (minimal rights) it simply answers `Unknown`. `Idle` also for a console process; `Unknown` when the OS cannot say.
    pub fn wait_input_idle(&self, timeout: Duration) -> IdleResult {
        sys::wait_input_idle(&self.inner, self.pid, timeout)
    }

    /// Waits for the process to exit. `None` blocks forever.
    pub fn wait(&self, timeout: Option<Duration>) -> WaitResult {
        sys::wait(&self.inner, self.pid, timeout)
    }

    /// Like `wait`, true only when the process exited.
    pub fn wait_timeout(&self, timeout: Option<Duration>) -> bool {
        self.wait(timeout) == WaitResult::Exited
    }

    /// Terminates the process (hard kill) and its whole tree of descendants (listed BEFORE the
    /// kill, so a re-attached service whose job object is gone still loses its `npm` and
    /// `node` grandchildren), then waits (bounded) until none survives. On a
    /// re-attached handle the terminate right is requested now (and kept); if the OS refuses
    /// it, the process stays monitored and `Denied` is returned. The pid is re-checked
    /// against the creation time stored at attach, so a reused pid is never killed.
    pub fn terminate_group(&self) -> TerminateResult {
        if self.can_terminate {
            return Self::kill_tree(&self.inner, self.pid);
        }
        let mut k = crate::services::lock(&self.killer);
        if k.is_none() {
            let h = match sys::open_terminate(self.pid) {
                Ok(h) => h,
                Err(e) => {
                    return classify_terminate_open(
                        e.raw_os_error(),
                        sys::ACCESS_DENIED,
                        sys::NO_SUCH_PROCESS,
                    )
                }
            };
            match check_identity(
                self.created,
                sys::creation_time(&h, self.pid),
                self.image.as_deref(),
                sys::image_path(&h, self.pid).as_deref(),
            ) {
                Identity::Same => {}
                Identity::Different => return TerminateResult::Gone, // recycled pid
                Identity::Unknown => return TerminateResult::Unverified,
            }
            *k = Some(h);
        }
        k.as_ref()
            .map_or(TerminateResult::Failed(0), |h| Self::kill_tree(h, self.pid))
    }

    /// Kills the root and every descendant seen before the kill. `Survivors` when a
    /// descendant is still alive after `TREE_GONE_BOUND` (the root itself is then dead).
    fn kill_tree(h: &sys::Inner, pid: u32) -> TerminateResult {
        let kids = descendants(pid);
        let result = Self::kill(h, pid);
        for &kid in &kids {
            if let Ok(k) = sys::open_terminate(kid) {
                let _ = sys::terminate(&k, kid, false);
            }
        }
        let start = std::time::Instant::now();
        while !kids.iter().all(|&k| pid_gone(k)) {
            if start.elapsed() >= TREE_GONE_BOUND {
                return TerminateResult::Survivors;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        result
    }

    fn kill(h: &sys::Inner, pid: u32) -> TerminateResult {
        match sys::terminate(h, pid, true) {
            Ok(()) => TerminateResult::Done,
            Err(code) => classify_refused_kill(
                classify_terminate_open(
                    Some(code as i32),
                    sys::ACCESS_DENIED,
                    sys::NO_SUCH_PROCESS,
                ),
                || sys::wait(h, pid, Some(Duration::ZERO)) == WaitResult::Exited,
            ),
        }
    }
}

impl crate::graceful::Stoppable for ProcHandle {
    fn wait_exit(&self, timeout: Duration) -> bool {
        self.wait_timeout(Some(timeout))
    }

    fn terminate(&self) -> TerminateResult {
        self.terminate_group()
    }
}

/// Windows job object used ONLY to stop a whole process tree (the daemon, the web dev
/// server). It is named so a later launcher run can reopen it, and it has no
/// kill-on-close limit: closing the launcher never stops the tree.
pub struct TreeJob {
    inner: sys::JobInner,
}

impl TreeJob {
    /// Opens the named job, creating it when missing. `None` if unsupported.
    pub fn open_or_create(name: &str) -> Option<Self> {
        sys::job_open_or_create(name).map(|inner| Self { inner })
    }

    /// Opens an existing named job only.
    pub fn open(name: &str) -> Option<Self> {
        sys::job_open(name).map(|inner| Self { inner })
    }

    /// Puts a process (and so its future children) in the job. Needs a spawned handle
    /// (`PROCESS_SET_QUOTA | PROCESS_TERMINATE`, see `ProcHandle::open_spawned`).
    pub fn assign(&self, p: &ProcHandle) -> bool {
        sys::job_assign(&self.inner, &p.inner)
    }

    /// Terminates every process of the job.
    pub fn terminate(&self) -> bool {
        sys::job_terminate(&self.inner)
    }

    /// Whether the process belongs to the job (`None`: the OS cannot say).
    pub fn contains(&self, p: &ProcHandle) -> Option<bool> {
        sys::job_contains(&self.inner, &p.inner)
    }
}

/// Resumes a process created with `CREATE_SUSPENDED` (its only thread). Windows only; an
/// error elsewhere. Returns the number of threads resumed.
pub fn resume_main_thread(pid: u32) -> std::io::Result<u32> {
    sys::resume_threads(pid)
}

/// Fills `buf` with OS random bytes.
pub fn random_bytes(buf: &mut [u8]) -> std::io::Result<()> {
    sys::random(buf)
}

#[cfg(windows)]
mod sys {
    use super::Duration;
    use super::{classify_wait, IdleResult, WaitResult, WAIT_TIMEOUT};
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, FILETIME, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };
    use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next,
        PROCESSENTRY32W, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, OpenJobObjectW,
        TerminateJobObject,
    };
    use windows_sys::Win32::System::SystemServices::{
        JOB_OBJECT_ASSIGN_PROCESS, JOB_OBJECT_QUERY, JOB_OBJECT_TERMINATE,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, OpenThread, QueryFullProcessImageNameW, ResumeThread,
        TerminateProcess, WaitForInputIdle, WaitForSingleObject, INFINITE,
        PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
        PROCESS_TERMINATE, THREAD_SUSPEND_RESUME,
    };

    /// `ERROR_INVALID_PARAMETER`: what `OpenProcess` returns for a pid that does not exist.
    /// (`ERROR_ACCESS_DENIED` = 5 means it exists but we may not open it.)
    pub const NO_SUCH_PROCESS: i32 = 87;

    /// Closes the handle on drop.
    pub struct Owned(HANDLE);
    // SAFETY: a kernel handle value may be used from any thread.
    unsafe impl Send for Owned {}
    unsafe impl Sync for Owned {}
    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: the handle is owned and valid (non-null) by construction.
            unsafe { CloseHandle(self.0) };
        }
    }

    pub type Inner = Owned;
    pub type JobInner = Owned;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    /// `ERROR_ACCESS_DENIED`.
    pub const ACCESS_DENIED: i32 = 5;

    fn open_with(pid: u32, rights: u32) -> io::Result<Inner> {
        // SAFETY: plain FFI call; a null return means failure.
        let h = unsafe { OpenProcess(rights, 0, pid) };
        if h.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Owned(h))
        }
    }

    /// `full`: the spawn path (terminate, job assignment, `WaitForInputIdle`). Otherwise only
    /// the minimal rights of the liveness wait and the identity check.
    pub fn open(pid: u32, full: bool) -> io::Result<Inner> {
        let minimal = SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        let rights = if full {
            minimal | PROCESS_QUERY_INFORMATION | PROCESS_TERMINATE | PROCESS_SET_QUOTA
        } else {
            minimal
        };
        open_with(pid, rights)
    }

    /// Terminate right, plus the limited query needed to re-check the identity.
    pub fn open_terminate(pid: u32) -> io::Result<Inner> {
        open_with(pid, PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION)
    }

    fn ft(f: FILETIME) -> u64 {
        (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
    }

    pub fn creation_time(h: &Inner, _pid: u32) -> Option<u64> {
        let z = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut c, mut e, mut k, mut u) = (z, z, z, z);
        // SAFETY: valid handle, four valid out pointers.
        let ok = unsafe { GetProcessTimes(h.0, &mut c, &mut e, &mut k, &mut u) };
        (ok != 0).then(|| ft(c))
    }

    pub fn image_path(h: &Inner, _pid: u32) -> Option<String> {
        // 32768 is the longest path Windows allows; a short buffer would make a valid
        // daemon look like a foreign process and its pid file would be deleted.
        let mut buf = vec![0u16; 32768];
        let mut len = buf.len() as u32;
        // SAFETY: buffer and length describe the same writable memory.
        let ok = unsafe { QueryFullProcessImageNameW(h.0, 0, buf.as_mut_ptr(), &mut len) };
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }

    pub fn wait(h: &Inner, _pid: u32, timeout: Option<Duration>) -> WaitResult {
        let ms = match timeout {
            None => INFINITE,
            // INFINITE is u32::MAX: clamp below it.
            Some(d) => d.as_millis().min(u128::from(INFINITE - 1)) as u32,
        };
        // SAFETY: valid handle with SYNCHRONIZE access.
        let ret = unsafe { WaitForSingleObject(h.0, ms) };
        // SAFETY: reads the calling thread's last error.
        classify_wait(ret, || unsafe { GetLastError() })
    }

    pub fn wait_input_idle(h: &Inner, _pid: u32, timeout: Duration) -> IdleResult {
        let ms = timeout.as_millis().min(u128::from(INFINITE - 1)) as u32;
        // SAFETY: valid handle with SYNCHRONIZE | PROCESS_QUERY_INFORMATION access.
        match unsafe { WaitForInputIdle(h.0, ms) } {
            0 => IdleResult::Idle,
            WAIT_TIMEOUT => IdleResult::TimedOut,
            _ => IdleResult::Unknown, // WAIT_FAILED (no queue, ...)
        }
    }

    /// Resumes the threads of a process created suspended (Toolhelp snapshot of the system
    /// threads, filtered by owner pid; `ResumeThread` on each). A process created with
    /// `CREATE_SUSPENDED` has exactly one thread, so this only ever touches that one.
    pub fn resume_threads(pid: u32) -> io::Result<u32> {
        // SAFETY: plain FFI; INVALID_HANDLE_VALUE (not null) signals failure here.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snap == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let snap = Owned(snap);
        // SAFETY: THREADENTRY32 is plain data; dwSize must be set before the first call.
        let mut e: THREADENTRY32 = unsafe { std::mem::zeroed() };
        e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut resumed = 0u32;
        // SAFETY: valid snapshot handle and entry with dwSize set.
        let mut more = unsafe { Thread32First(snap.0, &mut e) } != 0;
        while more {
            if e.th32OwnerProcessID == pid {
                // SAFETY: plain FFI; a null return means failure.
                let t = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, e.th32ThreadID) };
                if t.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let t = Owned(t);
                // SAFETY: valid thread handle with THREAD_SUSPEND_RESUME; u32::MAX = failure.
                if unsafe { ResumeThread(t.0) } == u32::MAX {
                    return Err(io::Error::last_os_error());
                }
                resumed += 1;
            }
            // SAFETY: as above.
            more = unsafe { Thread32Next(snap.0, &mut e) } != 0;
        }
        if resumed == 0 {
            Err(io::Error::other("no thread found to resume"))
        } else {
            Ok(resumed)
        }
    }

    /// `(pid, parent pid)` of every process (Toolhelp snapshot); empty when the OS refuses.
    pub fn process_pairs() -> Vec<(u32, u32)> {
        // SAFETY: plain FFI; INVALID_HANDLE_VALUE signals failure.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE {
            return Vec::new();
        }
        let snap = Owned(snap);
        // SAFETY: PROCESSENTRY32W is plain data; dwSize must be set before the first call.
        let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut out = Vec::new();
        // SAFETY: valid snapshot handle and entry with dwSize set.
        let mut more = unsafe { Process32FirstW(snap.0, &mut e) } != 0;
        while more {
            out.push((e.th32ProcessID, e.th32ParentProcessID));
            // SAFETY: as above.
            more = unsafe { Process32NextW(snap.0, &mut e) } != 0;
        }
        out
    }

    /// `Err(last error)` on failure.
    pub fn terminate(h: &Inner, _pid: u32, _group: bool) -> Result<(), u32> {
        // SAFETY: valid handle with PROCESS_TERMINATE access.
        if unsafe { TerminateProcess(h.0, 1) } != 0 {
            Ok(())
        } else {
            // SAFETY: reads the calling thread's last error.
            Err(unsafe { GetLastError() })
        }
    }

    fn job_name(name: &str) -> Vec<u16> {
        wide(&format!("Local\\{name}"))
    }

    pub fn job_open_or_create(name: &str) -> Option<JobInner> {
        let n = job_name(name);
        // SAFETY: null security attributes, NUL terminated name. An existing
        // job of that name is returned as a new handle.
        let h = unsafe { CreateJobObjectW(std::ptr::null(), n.as_ptr()) };
        (!h.is_null()).then_some(Owned(h))
    }

    pub fn job_open(name: &str) -> Option<JobInner> {
        let n = job_name(name);
        // SAFETY: NUL terminated name.
        let h = unsafe {
            OpenJobObjectW(
                JOB_OBJECT_TERMINATE | JOB_OBJECT_ASSIGN_PROCESS | JOB_OBJECT_QUERY,
                0,
                n.as_ptr(),
            )
        };
        (!h.is_null()).then_some(Owned(h))
    }

    pub fn job_assign(j: &JobInner, p: &Inner) -> bool {
        // SAFETY: both handles valid; the process handle has the needed rights.
        unsafe { AssignProcessToJobObject(j.0, p.0) != 0 }
    }

    pub fn job_contains(j: &JobInner, p: &Inner) -> Option<bool> {
        let mut result = 0;
        // SAFETY: both handles valid (process: PROCESS_QUERY_LIMITED_INFORMATION, job:
        // JOB_OBJECT_QUERY, or all access when created); `result` is a valid out pointer.
        let ok = unsafe { IsProcessInJob(p.0, j.0, &mut result) };
        (ok != 0).then_some(result != 0)
    }

    pub fn job_terminate(j: &JobInner) -> bool {
        // SAFETY: valid job handle with JOB_OBJECT_TERMINATE.
        unsafe { TerminateJobObject(j.0, 1) != 0 }
    }

    pub fn random(buf: &mut [u8]) -> io::Result<()> {
        // SAFETY: null algorithm + SYSTEM_PREFERRED_RNG flag; buffer is valid.
        let st = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                buf.as_mut_ptr(),
                buf.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if st >= 0 {
            Ok(())
        } else {
            Err(io::Error::other(format!("BCryptGenRandom failed: {st:#x}")))
        }
    }
}

#[cfg(not(windows))]
mod sys {
    use super::{Duration, IdleResult, WaitResult};
    use std::io;
    use std::time::Instant;

    /// `ESRCH`: `kill(pid, 0)` on a pid that does not exist (`EPERM` = exists, not ours).
    pub const NO_SUCH_PROCESS: i32 = 3;

    /// Pid only: there is no handle to own.
    pub struct Pid;
    pub type Inner = Pid;
    pub struct NoJob;
    pub type JobInner = NoJob;

    /// `EPERM`.
    pub const ACCESS_DENIED: i32 = 1;

    pub fn open(pid: u32, _full: bool) -> io::Result<Inner> {
        // SAFETY: signal 0 only checks existence.
        if unsafe { libc::kill(pid as i32, 0) } == 0 {
            Ok(Pid)
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// Fields of /proc/<pid>/stat after the command name: (state, starttime).
    fn stat(pid: u32) -> Option<(char, u64)> {
        let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rest = &s[s.rfind(')')? + 2..];
        let f: Vec<&str> = rest.split(' ').collect();
        Some((f.first()?.chars().next()?, f.get(19)?.parse().ok()?))
    }

    pub fn creation_time(_h: &Inner, pid: u32) -> Option<u64> {
        stat(pid).map(|s| s.1)
    }

    pub fn image_path(_h: &Inner, pid: u32) -> Option<String> {
        std::fs::read_link(format!("/proc/{pid}/exe"))
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
    }

    fn gone(pid: u32) -> bool {
        match stat(pid) {
            Some((state, _)) => state == 'Z' || state == 'X',
            None => true,
        }
    }

    pub fn wait(_h: &Inner, pid: u32, timeout: Option<Duration>) -> WaitResult {
        let start = Instant::now();
        loop {
            if gone(pid) {
                return WaitResult::Exited;
            }
            match timeout {
                Some(t) if start.elapsed() >= t => return WaitResult::TimedOut,
                _ => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    }

    pub fn wait_input_idle(_h: &Inner, _pid: u32, _timeout: Duration) -> IdleResult {
        IdleResult::Unknown // no such notion: the caller falls back to its bound
    }

    pub fn open_terminate(pid: u32) -> io::Result<Inner> {
        open(pid, false)
    }

    /// `(pid, parent pid)` of every process, read from /proc.
    pub fn process_pairs() -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            let Ok(s) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
                continue;
            };
            let ppid = s
                .rfind(')')
                .and_then(|i| s[i + 2..].split(' ').nth(1)?.parse().ok());
            if let Some(ppid) = ppid {
                out.push((pid, ppid));
            }
        }
        out
    }

    pub fn terminate(_h: &Inner, pid: u32, group: bool) -> Result<(), u32> {
        // SAFETY: plain signal delivery.
        unsafe {
            if group {
                libc::kill(-(pid as i32), libc::SIGKILL);
            }
            if libc::kill(pid as i32, libc::SIGKILL) == 0 {
                Ok(())
            } else {
                Err(io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32)
            }
        }
    }

    pub fn job_open_or_create(_name: &str) -> Option<JobInner> {
        None
    }
    pub fn job_open(_name: &str) -> Option<JobInner> {
        None
    }
    pub fn job_assign(_j: &JobInner, _p: &Inner) -> bool {
        false
    }
    pub fn job_terminate(_j: &JobInner) -> bool {
        false
    }
    pub fn job_contains(_j: &JobInner, _p: &Inner) -> Option<bool> {
        None
    }

    pub fn resume_threads(_pid: u32) -> io::Result<u32> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    pub fn random(buf: &mut [u8]) -> io::Result<()> {
        use std::io::Read;
        std::fs::File::open("/dev/urandom")?.read_exact(buf)
    }
}

#[cfg(test)]
#[path = "../tests/unit/process_handle_tests.rs"]
mod refused_kill_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_codes_are_classified() {
        assert_eq!(classify_wait(0, || 9), WaitResult::Exited);
        assert_eq!(classify_wait(258, || 9), WaitResult::TimedOut);
        assert_eq!(classify_wait(0xFFFF_FFFF, || 6), WaitResult::Failed(6));
        assert_eq!(classify_wait(0x80, || 0), WaitResult::Failed(0));
    }

    #[test]
    fn open_errors_are_classified() {
        // Windows: 87 = ERROR_INVALID_PARAMETER (no such pid), 5 = ERROR_ACCESS_DENIED.
        assert_eq!(
            classify_open_error(Some(87), 87),
            OpenFailure::NoSuchProcess
        );
        assert_eq!(classify_open_error(Some(5), 87), OpenFailure::Other);
        assert_eq!(classify_open_error(None, 87), OpenFailure::Other);
    }

    #[test]
    fn terminate_open_errors_are_classified() {
        assert_eq!(
            classify_terminate_open(Some(5), 5, 87),
            TerminateResult::Denied
        );
        assert_eq!(
            classify_terminate_open(Some(87), 5, 87),
            TerminateResult::Gone
        );
        assert_eq!(
            classify_terminate_open(Some(6), 5, 87),
            TerminateResult::Failed(6)
        );
        assert_eq!(
            classify_terminate_open(None, 5, 87),
            TerminateResult::Failed(0)
        );
    }

    #[test]
    fn identity_by_creation_time_then_by_image() {
        use Identity::*;
        assert_eq!(check_identity(Some(5), Some(5), None, None), Same);
        assert_eq!(check_identity(Some(5), Some(6), None, None), Different);
        assert_eq!(check_identity(Some(5), None, Some("a"), Some("a")), Unknown);
        // No creation time: image path decides (case and slash insensitive).
        assert_eq!(
            check_identity(
                None,
                None,
                Some("D:/AIDP/bin/aidp.exe"),
                Some("d:\\aidp\\bin\\aidp.exe")
            ),
            Same
        );
        assert_eq!(
            check_identity(None, Some(9), Some("a.exe"), Some("b.exe")),
            Different
        );
        // Nothing to compare with: never guess.
        assert_eq!(check_identity(None, None, None, Some("a.exe")), Unknown);
        assert_eq!(check_identity(None, None, Some("a.exe"), None), Unknown);
        assert_eq!(check_identity(None, None, None, None), Unknown);
    }

    #[cfg(unix)]
    #[test]
    fn unknown_identity_refuses_to_terminate() {
        let mut c = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let mut h = ProcHandle::open(c.id()).unwrap();
        // Simulate a handle with neither creation time nor image.
        h.created = None;
        h.image = None;
        assert_eq!(h.terminate_group(), TerminateResult::Unverified);
        assert!(h.is_alive());
        // With the image known (old-style pid file validated at attach) it proceeds.
        h.image = sys::image_path(&h.inner, h.pid);
        assert_eq!(h.terminate_group(), TerminateResult::Done);
        let _ = c.wait();
    }

    #[test]
    fn minimal_handle_waits_and_identifies_without_terminate_rights() {
        let me = ProcHandle::open(std::process::id()).unwrap();
        assert!(!me.can_terminate);
        assert!(me.is_alive());
        assert!(me.creation_time().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn reattached_handle_terminates_lazily() {
        let mut c = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let h = ProcHandle::open(c.id()).unwrap();
        assert!(h.killer.lock().unwrap().is_none());
        assert_eq!(h.terminate_group(), TerminateResult::Done);
        assert!(h.killer.lock().unwrap().is_some());
        let _ = c.wait();
        assert!(h.wait_timeout(Some(Duration::from_secs(2))));
    }

    #[test]
    fn tree_of_lists_all_descendants_once() {
        let pairs = [(2, 1), (3, 2), (4, 3), (5, 9), (1, 4)];
        let mut t = tree_of(1, &pairs, |_| None);
        t.sort();
        assert_eq!(t, [2, 3, 4]);
    }

    /// Pid 100 was reused at time 50: 200, born at 10, belongs to the dead process.
    #[test]
    fn tree_of_skips_the_orphans_of_a_recycled_parent_pid() {
        let pairs = [(200, 100), (201, 200), (300, 100), (301, 300), (302, 300)];
        let born = |pid| match pid {
            100 => Some(50),
            200 => Some(10),
            201 => Some(60),
            300 => Some(50),
            301 => Some(70),
            302 => Some(20),
            _ => None,
        };
        let mut tree = tree_of(100, &pairs, born);
        tree.sort();
        assert_eq!(tree, [300, 301]);
    }

    /// A process that has a child and a grandchild (`cmd /c cmd /c ping`, `sh -c "sh -c ..."`).
    fn spawn_tree() -> std::process::Child {
        #[cfg(windows)]
        let (prog, args) = ("cmd", ["/c", "cmd /c ping -n 60 127.0.0.1"]);
        #[cfg(not(windows))]
        let (prog, args) = ("sh", ["-c", "sh -c 'sleep 60; true'; true"]);
        std::process::Command::new(prog).args(args).spawn().unwrap()
    }

    fn wait_for_tree(pid: u32) -> Vec<u32> {
        for _ in 0..100 {
            let kids = descendants(pid);
            if kids.len() >= 2 {
                return kids;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("tree of {pid} never grew: {:?}", descendants(pid));
    }

    #[test]
    fn terminate_group_kills_the_grandchildren_of_a_spawned_process() {
        let mut c = spawn_tree();
        let kids = wait_for_tree(c.id());
        let h = ProcHandle::open_spawned(c.id()).unwrap();
        assert_ne!(h.terminate_group(), TerminateResult::Survivors);
        let _ = c.wait();
        assert!(kids.iter().all(|&k| pid_gone(k)), "survivors in {kids:?}");
    }

    #[test]
    fn reattached_service_by_pid_file_loses_its_whole_tree() {
        let mut c = spawn_tree();
        let kids = wait_for_tree(c.id());
        let dir = std::env::temp_dir().join(format!("aidp-tree-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("web.pid");
        let h = ProcHandle::open(c.id()).unwrap();
        let entry = crate::pidfile::PidEntry {
            pid: c.id(),
            created: h.creation_time(),
        };
        drop(h);
        crate::pidfile::write(&path, &entry).unwrap();
        let crate::pidfile::Attach::Attached(h) = crate::pidfile::attach(&path, None) else {
            panic!("not re-attached");
        };
        assert_ne!(h.terminate_group(), TerminateResult::Survivors);
        let _ = c.wait();
        assert!(kids.iter().all(|&k| pid_gone(k)), "survivors in {kids:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_pid_is_no_such_process_on_this_platform() {
        let e = match ProcHandle::open(4_000_000_000) {
            Err(e) => e,
            Ok(_) => panic!("pid must not exist"),
        };
        assert_eq!(open_failure(&e), OpenFailure::NoSuchProcess);
    }
}
