//! Decides when the service log files must be read. Pure logic with an injectable clock
//! (`now` is passed in): nothing here touches the disk or the real time.
//!
//! Tailing is active for a service only while an operation concerning it is in progress
//! (a start operation lasts until `startup::wait` says the service is up, see that module).
//! Each end of activity (operation end, self exit) gives one final read. With nothing
//! active and nothing pending, `tick` reads nothing and asks for no wake-up.
//!
//! Safety net: every operation is identified by an id and has a start time. The ends are sent
//! by an RAII guard (`jobs::OpGuard`), so a panic or an early return still ends the operation;
//! as a last resort an operation not ended after `MAX_OP` is force-ended by `tick` (one log
//! line, reported through `take_forced`), so the periodic reads cannot go on forever.
//! Builds are not operations of the gate: their output comes through pipes (`jobs::pump`).

use crate::services::Kind;
use std::time::{Duration, Instant};

/// Number of services.
const N: usize = Kind::COUNT;
/// Period of the reads while an operation is in progress.
pub const PERIOD: Duration = Duration::from_secs(1);
/// Longest an operation may stay open. The longest legitimate ones are a daemon stop (30 s
/// grace + 5 s) and a start (10 s readiness bound); five minutes is far above that.
pub const MAX_OP: Duration = Duration::from_secs(300);

/// Identifies one operation, so that a late end of a force-ended operation is ignored.
pub type OpId = u64;

#[derive(Default)]
pub struct Gate {
    /// Operations in progress per service: id and begin time.
    ops: [Vec<(OpId, Instant)>; N],
    /// A final read is owed.
    final_read: [bool; N],
    last_read: [Option<Instant>; N],
    /// Services whose operation was force-ended since the last `take_forced`.
    forced: Vec<usize>,
}

impl Gate {
    /// Operation `id` concerning service `k` begins at `now`.
    pub fn begin(&mut self, k: usize, id: OpId, now: Instant) {
        self.ops[k].push((id, now));
    }

    /// Operation `id` on `k` ended (stop done, start failed, service up, guard dropped...):
    /// final read. An unknown id (already force-ended) is ignored.
    pub fn end(&mut self, k: usize, id: OpId) {
        let before = self.ops[k].len();
        self.ops[k].retain(|(i, _)| *i != id);
        if self.ops[k].len() != before {
            self.final_read[k] = true;
        }
    }

    /// The service exited by itself: one final read so the reason is visible.
    pub fn self_exit(&mut self, k: usize) {
        self.final_read[k] = true;
    }

    /// Services whose stuck operation was force-ended (one entry per operation).
    pub fn take_forced(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.forced)
    }

    /// Calls `read(k)` for every service that must be read now, and returns when `tick`
    /// must be called again (`None` = never, nothing is pending).
    pub fn tick(&mut self, now: Instant, read: &mut dyn FnMut(usize)) -> Option<Duration> {
        let mut wake = None;
        for k in 0..N {
            let before = self.ops[k].len();
            for _ in self.ops[k]
                .iter()
                .filter(|(_, t)| now.saturating_duration_since(*t) >= MAX_OP)
            {
                self.forced.push(k);
            }
            self.ops[k].retain(|(_, t)| now.saturating_duration_since(*t) < MAX_OP);
            if self.ops[k].len() != before {
                self.final_read[k] = true;
            }
            let active = !self.ops[k].is_empty();
            let due = self.last_read[k].is_none_or(|t| now.duration_since(t) >= PERIOD);
            if self.final_read[k] || (active && due) {
                // Periodic read during an operation, or the one final read owed.
                self.final_read[k] = false;
                self.last_read[k] = Some(now);
                read(k);
            }
            if active {
                wake = Some(PERIOD);
            }
        }
        wake
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        t0: Instant,
        reads: Vec<usize>,
    }

    impl Fake {
        fn new() -> Self {
            Self {
                t0: Instant::now(),
                reads: Vec::new(),
            }
        }
        fn at(&self, s: u64) -> Instant {
            self.t0 + Duration::from_secs(s)
        }
        fn tick(&mut self, g: &mut Gate, s: u64) -> Option<Duration> {
            let now = self.at(s);
            let reads = &mut self.reads;
            g.tick(now, &mut |k| reads.push(k))
        }
    }

    #[test]
    fn idle_reads_nothing_and_never_wakes() {
        let mut f = Fake::new();
        let mut g = Gate::default();
        for s in 0..100 {
            assert_eq!(f.tick(&mut g, s), None);
        }
        assert!(f.reads.is_empty());
    }

    #[test]
    fn operation_reads_periodically_then_final_read_once() {
        let mut f = Fake::new();
        let mut g = Gate::default();
        g.begin(1, 1, f.at(0));
        assert_eq!(f.tick(&mut g, 0), Some(PERIOD));
        assert_eq!(f.reads, vec![1]);
        f.tick(&mut g, 0); // same instant: throttled
        assert_eq!(f.reads.len(), 1);
        f.tick(&mut g, 1);
        assert_eq!(f.reads.len(), 2);
        g.end(1, 1);
        assert_eq!(f.tick(&mut g, 1), None); // final read, then nothing
        assert_eq!(f.reads.len(), 3);
        for s in 2..50 {
            assert_eq!(f.tick(&mut g, s), None);
        }
        assert_eq!(f.reads.len(), 3);
    }

    #[test]
    fn overlapping_operations_on_different_services() {
        let mut f = Fake::new();
        let mut g = Gate::default();
        g.begin(0, 1, f.at(0));
        g.begin(1, 2, f.at(0));
        f.tick(&mut g, 0);
        assert_eq!(f.reads, vec![0, 1]);
        g.end(0, 1);
        f.reads.clear();
        f.tick(&mut g, 1);
        assert_eq!(f.reads, vec![0, 1]); // 0 final, 1 still active
        f.reads.clear();
        f.tick(&mut g, 2);
        assert_eq!(f.reads, vec![1]); // 0 is no longer read
        g.end(1, 2);
        f.reads.clear();
        f.tick(&mut g, 3);
        assert_eq!(f.reads, vec![1]);
        assert_eq!(f.tick(&mut g, 4), None);
        assert_eq!(f.reads, vec![1]);
    }

    #[test]
    fn two_operations_on_the_same_service_overlap() {
        let mut f = Fake::new();
        let mut g = Gate::default();
        g.begin(0, 1, f.at(0));
        g.begin(0, 2, f.at(0));
        g.end(0, 1);
        f.tick(&mut g, 0);
        f.tick(&mut g, 1);
        f.tick(&mut g, 2);
        assert_eq!(f.reads.len(), 3); // still one operation in progress
        g.end(0, 2);
        f.tick(&mut g, 3);
        assert_eq!(f.tick(&mut g, 4), None);
        assert_eq!(f.reads.len(), 4);
    }

    #[test]
    fn self_exit_does_one_final_read() {
        let mut f = Fake::new();
        let mut g = Gate::default();
        g.self_exit(2);
        assert_eq!(f.tick(&mut g, 0), None);
        assert_eq!(f.reads, vec![2]);
        assert_eq!(f.tick(&mut g, 1), None);
        assert_eq!(f.reads.len(), 1);
    }

    #[test]
    fn unknown_end_is_ignored_and_owes_no_read() {
        let mut f = Fake::new();
        let mut g = Gate::default();
        g.end(0, 99);
        g.end(0, 99);
        assert_eq!(f.tick(&mut g, 0), None);
        assert!(f.reads.is_empty());
    }

    #[test]
    fn stuck_operation_is_force_ended_at_the_bound_then_nothing_is_read() {
        let mut f = Fake::new();
        let mut g = Gate::default();
        g.begin(1, 7, f.at(0));
        let max = MAX_OP.as_secs();
        for s in 0..max {
            assert_eq!(f.tick(&mut g, s), Some(PERIOD));
        }
        assert!(g.take_forced().is_empty());
        let n = f.reads.len();
        assert_eq!(n as u64, max); // one read per second until the bound
                                   // At the bound: forced, one final read, no more wake-up.
        assert_eq!(f.tick(&mut g, max), None);
        assert_eq!(g.take_forced(), vec![1]);
        assert!(g.take_forced().is_empty());
        let after = f.reads.len();
        assert!(after <= n + 1);
        for s in max + 1..max + 100 {
            assert_eq!(f.tick(&mut g, s), None);
        }
        assert_eq!(f.reads.len(), after); // idle again: zero reads
    }

    #[test]
    fn late_end_of_a_forced_operation_does_not_end_another_one() {
        let mut f = Fake::new();
        let mut g = Gate::default();
        g.begin(0, 1, f.at(0));
        let max = MAX_OP.as_secs();
        g.begin(0, 2, f.at(max - 1)); // a younger, legitimate operation
        f.tick(&mut g, max);
        assert_eq!(g.take_forced(), vec![0]);
        g.end(0, 1); // the stuck one finally ends: ignored
        f.reads.clear();
        assert_eq!(f.tick(&mut g, max + 1), Some(PERIOD)); // op 2 still active
        assert_eq!(f.reads, vec![0]);
    }
}
