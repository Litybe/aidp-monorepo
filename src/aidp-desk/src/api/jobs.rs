//! Fixed pool of 4 blocking workers. Results come back through an mpsc channel + `request_repaint`.
use super::client::{ApiError, Client};
use std::any::Any;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub const WORKERS: usize = 4;

pub type Payload = Box<dyn Any + Send + Sync>;
pub type Call = Box<dyn FnOnce(&Client) -> Result<Payload, ApiError> + Send>;

pub struct Done {
    pub key: String,
    pub result: Result<Payload, ApiError>,
}

pub struct Jobs {
    tx: Sender<(String, Call)>,
    rx: Receiver<Done>,
}

/// Boxes a typed result as a job payload.
pub fn typed<T: Send + Sync + 'static>(r: Result<T, ApiError>) -> Result<Payload, ApiError> {
    r.map(|v| Box::new(v) as Payload)
}

impl Jobs {
    pub fn new(client: Client, ctx: egui::Context) -> Self {
        let (tx, jobs_rx) = channel::<(String, Call)>();
        let (done_tx, rx) = channel::<Done>();
        let jobs_rx = Arc::new(Mutex::new(jobs_rx));
        for _ in 0..WORKERS {
            let (jobs_rx, done_tx, client, ctx) = (
                jobs_rx.clone(),
                done_tx.clone(),
                client.clone(),
                ctx.clone(),
            );
            std::thread::spawn(move || loop {
                let next = jobs_rx.lock().unwrap().recv();
                let Ok((key, call)) = next else { return };
                let result = call(&client);
                if done_tx.send(Done { key, result }).is_err() {
                    return;
                }
                ctx.request_repaint();
            });
        }
        Jobs { tx, rx }
    }

    /// Runs `call` on a worker; the result shows up in `drain()` under `key`.
    pub fn request(
        &self,
        key: impl Into<String>,
        call: impl FnOnce(&Client) -> Result<Payload, ApiError> + Send + 'static,
    ) {
        let _ = self.tx.send((key.into(), Box::new(call)));
    }

    /// Finished jobs since the last call (UI thread, once per frame).
    pub fn drain(&self) -> Vec<Done> {
        self.rx.try_iter().collect()
    }
}
