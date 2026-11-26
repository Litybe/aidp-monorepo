# aidp patch to tiny_http 0.12.0

Bug: `TaskPool::spawn` decides "wake an idle worker or create a thread" from `waiting_tasks`.
That counter is only decremented after the woken worker re-acquires the lock. A second `spawn`
arriving in that window still sees one waiting worker, queues its task and creates no thread.
If the first task holds its worker (keep-alive, SSE, stalled body), the queued connection gets no
thread until another connection closes.

Change (`src/util/task_pool.rs`, marked `// aidp patch:`): `spawn` queues the task only when
`waiting_tasks > queue.len()` (idle workers exceed tasks already queued for them, both read under
the queue lock); otherwise it creates a thread. The worker loop is untouched, so there is no double
decrement; min threads and idle timeout are unchanged. `Cargo.toml` also drops the dev-dependencies.

Drop the patch: when an upstream tiny_http release fixes `spawn`, bump the version, remove the
`[patch.crates-io]` entry in the workspace `Cargo.toml` and delete `vendor/tiny_http/`.

Second change (`src/lib.rs`, marked `// aidp patch:`): `#![allow(unused_imports, dead_code)]` silences
two upstream warnings (unused `SequentialWriter` import in `src/util/mod.rs`, unused trait
`MustBeShareDummy`). No logic changes; it is dropped with the vendored copy.
