use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn process(pid: u32, command_line: &str) -> UnityProcess {
    UnityProcess {
        pid,
        command_line: command_line.to_string(),
    }
}

struct CountingSource(Arc<AtomicUsize>);

impl ProcessSource for CountingSource {
    fn unity_processes(&self) -> Vec<UnityProcess> {
        self.0.fetch_add(1, Ordering::SeqCst);
        vec![process(1, "Unity.exe -projectpath D:/x")]
    }
}

#[test]
fn listing_is_cached_until_the_ttl_expires() {
    let calls = Arc::new(AtomicUsize::new(0));
    let cached = CachedProcesses::new(
        Box::new(CountingSource(calls.clone())),
        Duration::from_secs(60),
    );

    cached.list();
    cached.list();
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let expired = CachedProcesses::new(Box::new(CountingSource(calls.clone())), Duration::ZERO);
    expired.list();
    expired.list();
    let deadline = Instant::now() + Duration::from_secs(5);
    while calls.load(Ordering::SeqCst) < 3 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 3);
}
