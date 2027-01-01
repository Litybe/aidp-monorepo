//! Restart and wake-ups: session end on the bus, GitHub webhook, 60 s timer.

use super::FlowEngine;
use crate::models::enums::FlowWorker;
use aidp_gateway_base::models::bus_event::BusEvent;
use aidp_gateway_base::models::constants::flow_facts::{OUTPUT_RUN_ID, OUTPUT_SESSION_ID};
use aidp_gateway_base::shutdown::Shutdown;
use aidp_gateway_base::threads;
use aidp_gateway_runs::native_runs::EVENT_RUN_ENDED;
use aidp_gateway_sessions::sessions::EVENT_SESSION_ENDED;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// Interval of the timer that polls every active run.
pub const TICK_INTERVAL: Duration = Duration::from_secs(60);
const BUS_RECV_TIMEOUT: Duration = Duration::from_millis(500);

/// Polls every active run (sessions, waits, budget retries): at start, on the timer, on a webhook.
/// Returns how many runs were examined.
pub fn resume_all(engine: &Arc<FlowEngine>) -> usize {
    engine.executor().reconcile_all()
}

/// The hook point for the GitHub webhook: any delivery re-polls the waits.
/// `payload` is the webhook body; its content is not needed to decide.
pub fn wake_from_webhook(engine: &Arc<FlowEngine>, _payload: &Value) -> usize {
    resume_all(engine)
}

/// The resident threads of the flow engine.
pub struct Background {
    handles: Vec<JoinHandle<()>>,
}

impl Background {
    /// Waits for the threads to exit; set the shutdown flag first.
    pub fn join(self) {
        for handle in self.handles {
            let _ = handle.join();
        }
    }
}

/// Starts the timer thread and the bus listener thread. Both stop at `shutdown`.
pub fn spawn_background(
    engine: &Arc<FlowEngine>,
    shutdown: Arc<Shutdown>,
    interval: Duration,
) -> Background {
    let timer = {
        let (engine, shutdown) = (engine.clone(), shutdown.clone());
        std::thread::spawn(move || run_timer(&engine, &shutdown, interval))
    };
    let listener = {
        let (engine, shutdown) = (engine.clone(), shutdown);
        std::thread::spawn(move || run_bus_listener(&engine, &shutdown))
    };
    Background {
        handles: vec![timer, listener],
    }
}

fn run_timer(engine: &Arc<FlowEngine>, shutdown: &Shutdown, interval: Duration) {
    let _loop = threads::enter_loop(FlowWorker::Timer.as_str());
    while !shutdown.is_set() && shutdown.sleep(interval) {
        threads::guarded(FlowWorker::Timer.as_str(), || resume_all(engine));
    }
}

/// `None` when the event does not wake the flows; else the session or run id it names, if any.
pub fn wake_owner(event: &Value) -> Option<Option<String>> {
    let event = BusEvent::deserialize(event).ok()?;
    let id_key = match event.ty.as_str() {
        EVENT_SESSION_ENDED => OUTPUT_SESSION_ID,
        EVENT_RUN_ENDED => OUTPUT_RUN_ID,
        _ => return None,
    };
    Some(event.data[id_key].as_str().map(str::to_string))
}

fn run_bus_listener(engine: &Arc<FlowEngine>, shutdown: &Shutdown) {
    let _loop = threads::enter_loop(FlowWorker::Bus.as_str());
    let receiver = engine.executor().ports.bus.subscribe();
    while !shutdown.is_set() {
        match receiver.recv_timeout(BUS_RECV_TIMEOUT) {
            Ok(event) => {
                if let Some(owner) = wake_owner(&event) {
                    threads::guarded(FlowWorker::Bus.as_str(), || {
                        engine.executor().reconcile_owner_first(owner.as_deref())
                    });
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/recovery_tests.rs"]
mod tests;
