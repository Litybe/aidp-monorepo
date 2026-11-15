//! Blocking worker pools: `READ_WORKERS` for reads, `ACTION_WORKERS` for actions, so a click's action never
//! waits behind slow GETs. Results come back through an mpsc channel + `request_repaint`.
use super::client::{ApiError, Client};
use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const READ_WORKERS: usize = 4;
pub const ACTION_WORKERS: usize = 2;

pub type Payload = Box<dyn Any + Send + Sync>;
pub type Call = Box<dyn FnOnce(&Client) -> Result<Payload, ApiError> + Send>;

pub struct Done {
    pub key: String,
    pub result: Result<Payload, ApiError>,
}

/// A queued job; `wanted` false when it is dequeued means nobody wants the result any more: skipped.
type Job = (String, Option<Arc<AtomicBool>>, Call);

pub struct Jobs {
    reads: Sender<Job>,
    actions: Sender<Job>,
    rx: Receiver<Done>,
    ctx: egui::Context,
}

/// Boxes a typed result as a job payload.
pub fn typed<T: Send + Sync + 'static>(r: Result<T, ApiError>) -> Result<Payload, ApiError> {
    r.map(|v| Box::new(v) as Payload)
}

fn pool(n: usize, done_tx: &Sender<Done>, client: &Client, ctx: &egui::Context) -> Sender<Job> {
    let (tx, jobs_rx) = channel::<Job>();
    let jobs_rx = Arc::new(Mutex::new(jobs_rx));
    for _ in 0..n {
        let (jobs_rx, done_tx, client, ctx) = (
            jobs_rx.clone(),
            done_tx.clone(),
            client.clone(),
            ctx.clone(),
        );
        std::thread::spawn(move || loop {
            let next = jobs_rx.lock().unwrap().recv();
            let Ok((key, wanted, call)) = next else {
                return;
            };
            if wanted.is_some_and(|w| !w.load(Ordering::Relaxed)) {
                continue;
            }
            let result = call(&client);
            if done_tx.send(Done { key, result }).is_err() {
                return;
            }
            ctx.request_repaint();
        });
    }
    tx
}

impl Jobs {
    pub fn new(client: Client, ctx: egui::Context) -> Self {
        let (done_tx, rx) = channel::<Done>();
        Jobs {
            reads: pool(READ_WORKERS, &done_tx, &client, &ctx),
            actions: pool(ACTION_WORKERS, &done_tx, &client, &ctx),
            rx,
            ctx,
        }
    }

    /// Runs a read on a worker; the result shows up in `drain()` under `key`.
    pub fn request(
        &self,
        key: impl Into<String>,
        call: impl FnOnce(&Client) -> Result<Payload, ApiError> + Send + 'static,
    ) {
        let _ = self.reads.send((key.into(), None, Box::new(call)));
    }

    /// Like `request`, skipped when `wanted` is false by the time a worker picks it up.
    pub fn request_if(
        &self,
        key: impl Into<String>,
        wanted: Arc<AtomicBool>,
        call: impl FnOnce(&Client) -> Result<Payload, ApiError> + Send + 'static,
    ) {
        let _ = self.reads.send((key.into(), Some(wanted), Box::new(call)));
    }

    /// Runs a user action on its own pool, never queued behind reads.
    pub fn action(
        &self,
        key: impl Into<String>,
        call: impl FnOnce(&Client) -> Result<Payload, ApiError> + Send + 'static,
    ) {
        let _ = self.actions.send((key.into(), None, Box::new(call)));
    }

    /// Asks for a repaint in `d` (a deferred refetch becomes due).
    pub fn repaint_after(&self, d: Duration) {
        self.ctx.request_repaint_after(d);
    }

    /// Finished jobs since the last call (UI thread, once per frame).
    pub fn drain(&self) -> Vec<Done> {
        self.rx.try_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_not_blocked_by_reads() {
        let jobs = Jobs::new(
            Client::new("http://127.0.0.1:1", None),
            egui::Context::default(),
        );
        let (gate_tx, gate_rx) = channel::<()>();
        let gate = Arc::new(Mutex::new(gate_rx));
        for i in 0..READ_WORKERS + 2 {
            let gate = gate.clone();
            jobs.request(format!("r{i}"), move |_| {
                let _ = gate.lock().unwrap().recv();
                typed(Ok::<_, ApiError>(0u8))
            });
        }
        jobs.action("a", |_| typed(Ok::<_, ApiError>(1u8)));
        let mut got = vec![];
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(5));
            got.extend(jobs.drain().into_iter().map(|d| d.key));
            if !got.is_empty() {
                break;
            }
        }
        assert_eq!(got, vec!["a".to_string()]);
        drop(gate_tx);
    }
}
