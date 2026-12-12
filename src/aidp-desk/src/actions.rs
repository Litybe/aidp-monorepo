//! POST / PUT / PATCH actions: pending / done / failed state per action id, toast on error, targeted
//! cache refresh on success (port of `refreshAfterAction`).
use crate::api::client::{ApiError, Method};
use crate::api::jobs::{typed, Done, Jobs};
use crate::api::keys::keys_after_action;
use crate::store::Store;
use crate::ui::toasts::Toasts;
use serde_json::Value;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const PREFIX: &str = "action:";
/// How long a "✓" stays next to a finished action button.
pub const DONE_FLASH: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq)]
pub enum ActionState {
    Idle,
    Pending,
    Done,
    Failed(ApiError),
}

struct Slot {
    state: ActionState,
    path: String,
    ok_msg: Option<String>,
    result: Option<Value>,
    finished: Option<Instant>,
}

pub struct Actions {
    jobs: Rc<Jobs>,
    slots: HashMap<String, Slot>,
    /// Paths of user actions that succeeded (not undo replays), drained by `take_ok_paths`.
    ok_paths: Vec<String>,
}

impl Actions {
    pub fn new(jobs: Rc<Jobs>) -> Self {
        Actions {
            jobs,
            slots: HashMap::new(),
            ok_paths: Vec::new(),
        }
    }

    pub fn take_ok_paths(&mut self) -> Vec<String> {
        std::mem::take(&mut self.ok_paths)
    }

    /// Fires `method path` (JSON `body`) as action `id`. Ignored while `id` is pending.
    /// `ok_msg`: toast on success (an error always toasts).
    pub fn send(
        &mut self,
        id: &str,
        method: Method,
        path: &str,
        body: Option<Value>,
        ok_msg: Option<&str>,
    ) {
        if self.state(id) == ActionState::Pending {
            return;
        }
        self.slots.insert(
            id.into(),
            Slot {
                state: ActionState::Pending,
                path: path.into(),
                ok_msg: ok_msg.map(Into::into),
                result: None,
                finished: None,
            },
        );
        let path = path.to_string();
        self.jobs.action(format!("{PREFIX}{id}"), move |c| {
            typed(c.send::<Value>(method, &path, body.as_ref()))
        });
    }

    pub fn state(&self, id: &str) -> ActionState {
        self.slots
            .get(id)
            .map_or(ActionState::Idle, |s| s.state.clone())
    }

    /// Time left of the "✓" flash after success (None when not flashing).
    pub fn flash_left(&self, id: &str) -> Option<Duration> {
        let s = self.slots.get(id)?;
        let left = DONE_FLASH.saturating_sub(s.finished?.elapsed());
        (s.state == ActionState::Done && !left.is_zero()).then_some(left)
    }

    /// The JSON the daemon answered to a finished action (once).
    pub fn take_result(&mut self, id: &str) -> Option<Value> {
        self.slots.get_mut(id)?.result.take()
    }

    /// A finished job (UI thread).
    pub fn finish(&mut self, done: Done, store: &mut Store, toasts: &mut Toasts) {
        let Some(id) = done.key.strip_prefix(PREFIX) else {
            return;
        };
        let replay = id.starts_with("undo:");
        let Some(slot) = self.slots.get_mut(id) else {
            return;
        };
        slot.finished = Some(Instant::now());
        match done.result {
            Ok(p) => {
                slot.state = ActionState::Done;
                if !replay {
                    self.ok_paths.push(slot.path.clone());
                }
                slot.result = p.downcast::<Value>().ok().map(|b| *b);
                for k in keys_after_action(&slot.path) {
                    store.invalidate(&k);
                }
                if let Some(m) = &slot.ok_msg {
                    toasts.ok(m);
                }
            }
            Err(e) => {
                toasts.err(&e.to_string());
                slot.state = ActionState::Failed(e);
            }
        }
    }

    /// Bounded: forgets finished actions older than a minute.
    pub fn gc(&mut self) {
        self.slots.retain(|_, s| {
            s.state == ActionState::Pending
                || s.finished
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
        });
    }
}
