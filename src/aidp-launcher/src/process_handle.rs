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

/// Maps a `WaitForSingleObject` return value (`last_error` is read only on failure).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn classify_wait(ret: u32, last_error: impl FnOnce() -> u32) -> WaitResult {
    const WAIT_OBJECT_0: u32 = 0;
    const WAIT_TIMEOUT: u32 = 258;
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

/// Owned reference to a running process, closed on drop. Dropping it never
/// stops the process.
pub struct ProcHandle {
    pid: u32,
    inner: sys::Inner,
}

impl ProcHandle {
    /// Opens a handle on an existing process (SYNCHRONIZE, query, terminate, set quota; the
    /// last one is required by `AssignProcessToJobObject`).
    pub fn open(pid: u32) -> std::io::Result<Self> {
        Ok(Self {
            pid,
            inner: sys::open(pid)?,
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
    /// most `timeout`. `Idle` also for a console process; `Unknown` when the OS cannot say.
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

    /// Terminates the process (hard kill) and, on non-Windows, its process
    /// group. Returns true if the call succeeded.
    pub fn terminate_group(&self) -> bool {
        sys::terminate(&self.inner, self.pid, true)
    }
}

impl crate::graceful::Stoppable for ProcHandle {
    fn wait_exit(&self, timeout: Duration) -> bool {
        self.wait_timeout(Some(timeout))
    }

    fn terminate(&self) {
        self.terminate_group();
    }
}

/// Windows job object used ONLY to stop a whole process tree (the web dev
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

    /// Puts a process (and so its future children) in the job.
    pub fn assign(&self, p: &ProcHandle) -> bool {
        sys::job_assign(&self.inner, &p.inner)
    }

    /// Terminates every process of the job.
    pub fn terminate(&self) -> bool {
        sys::job_terminate(&self.inner)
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
    use super::{classify_wait, IdleResult, WaitResult};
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
        CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, OpenJobObjectW, TerminateJobObject,
    };
    use windows_sys::Win32::System::SystemServices::{
        JOB_OBJECT_ASSIGN_PROCESS, JOB_OBJECT_TERMINATE,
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

    pub fn open(pid: u32) -> io::Result<Inner> {
        // SAFETY: plain FFI call; a null return means failure.
        let h = unsafe {
            OpenProcess(
                SYNCHRONIZE
                    | PROCESS_QUERY_INFORMATION // WaitForInputIdle
                    | PROCESS_QUERY_LIMITED_INFORMATION
                    | PROCESS_TERMINATE
                    | PROCESS_SET_QUOTA,
                0,
                pid,
            )
        };
        if h.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Owned(h))
        }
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
            258 => IdleResult::TimedOut, // WAIT_TIMEOUT
            _ => IdleResult::Unknown,    // WAIT_FAILED (no queue, ...)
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

    pub fn terminate(h: &Inner, _pid: u32, _group: bool) -> bool {
        // SAFETY: valid handle with PROCESS_TERMINATE access.
        unsafe { TerminateProcess(h.0, 1) != 0 }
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
                JOB_OBJECT_TERMINATE | JOB_OBJECT_ASSIGN_PROCESS,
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

    pub fn open(pid: u32) -> io::Result<Inner> {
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

    pub fn terminate(_h: &Inner, pid: u32, group: bool) -> bool {
        // SAFETY: plain signal delivery.
        unsafe {
            if group {
                libc::kill(-(pid as i32), libc::SIGKILL);
            }
            libc::kill(pid as i32, libc::SIGKILL) == 0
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

    pub fn resume_threads(_pid: u32) -> io::Result<u32> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    pub fn random(buf: &mut [u8]) -> io::Result<()> {
        use std::io::Read;
        std::fs::File::open("/dev/urandom")?.read_exact(buf)
    }
}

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
    fn missing_pid_is_no_such_process_on_this_platform() {
        let e = match ProcHandle::open(4_000_000_000) {
            Err(e) => e,
            Ok(_) => panic!("pid must not exist"),
        };
        assert_eq!(open_failure(&e), OpenFailure::NoSuchProcess);
    }
}
