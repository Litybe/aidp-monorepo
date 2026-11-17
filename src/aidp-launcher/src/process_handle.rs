//! Native process handles: the only module that talks to the OS about processes.
//!
//! Windows builds use Win32 (`windows-sys`); other platforms use a pid based
//! fallback so the crate still builds and its tests run on Linux.

use std::time::Duration;

/// Owned reference to a running process, closed on drop. Dropping it never
/// stops the process.
pub struct ProcHandle {
    pid: u32,
    inner: sys::Inner,
}

impl ProcHandle {
    /// Opens a handle on an existing process (SYNCHRONIZE, query, terminate).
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

    /// True while the process has not exited. No process creation, no disk.
    pub fn is_alive(&self) -> bool {
        !self.wait_timeout(Some(Duration::ZERO))
    }

    /// Waits for the process to exit. `None` blocks forever. Returns true if
    /// the process exited.
    pub fn wait_timeout(&self, timeout: Option<Duration>) -> bool {
        sys::wait(&self.inner, self.pid, timeout)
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

/// Fills `buf` with OS random bytes.
pub fn random_bytes(buf: &mut [u8]) -> std::io::Result<()> {
    sys::random(buf)
}

#[cfg(windows)]
mod sys {
    use super::Duration;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };
    use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, OpenJobObjectW, TerminateJobObject,
    };
    use windows_sys::Win32::System::SystemServices::{
        JOB_OBJECT_ASSIGN_PROCESS, JOB_OBJECT_TERMINATE,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
        WaitForSingleObject, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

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
                SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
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
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: buffer and length describe the same writable memory.
        let ok = unsafe { QueryFullProcessImageNameW(h.0, 0, buf.as_mut_ptr(), &mut len) };
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }

    pub fn wait(h: &Inner, _pid: u32, timeout: Option<Duration>) -> bool {
        let ms = match timeout {
            None => INFINITE,
            // INFINITE is u32::MAX: clamp below it.
            Some(d) => d.as_millis().min(u128::from(INFINITE - 1)) as u32,
        };
        // SAFETY: valid handle with SYNCHRONIZE access.
        unsafe { WaitForSingleObject(h.0, ms) == WAIT_OBJECT_0 }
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
    use super::Duration;
    use std::io;
    use std::time::Instant;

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

    pub fn wait(_h: &Inner, pid: u32, timeout: Option<Duration>) -> bool {
        let start = Instant::now();
        loop {
            if gone(pid) {
                return true;
            }
            match timeout {
                Some(t) if start.elapsed() >= t => return false,
                _ => std::thread::sleep(Duration::from_millis(50)),
            }
        }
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

    pub fn random(buf: &mut [u8]) -> io::Result<()> {
        use std::io::Read;
        std::fs::File::open("/dev/urandom")?.read_exact(buf)
    }
}
