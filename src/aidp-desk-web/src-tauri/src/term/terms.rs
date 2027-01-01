use super::frame::Frame;
use super::inst::Inst;
use crate::desk_error::DeskError;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;

#[derive(Default)]
pub struct Terms {
    /// Each terminal with the label of the window that opened it (a reloaded webview drops its own, not another window's).
    map: Mutex<HashMap<u32, (Arc<Inst>, String)>>,
    next: AtomicU32,
}

impl Terms {
    pub(super) fn add(&self, inst: Arc<Inst>, ch: Channel<Frame>, owner: &str) -> u32 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        inst.pump(ch);
        self.map
            .lock()
            .unwrap()
            .insert(id, (inst, owner.to_string()));
        id
    }

    /// Removes every terminal opened by window `owner`.
    fn take_owned(&self, owner: &str) -> Vec<Arc<Inst>> {
        let mut map = self.map.lock().unwrap();
        let ids: Vec<u32> = map
            .iter()
            .filter(|(_, (_, o))| o.as_str() == owner)
            .map(|(id, _)| *id)
            .collect();
        ids.iter()
            .filter_map(|id| map.remove(id))
            .map(|(inst, _)| inst)
            .collect()
    }

    /// Shuts down every terminal opened by window `owner` (page reload, window closed).
    pub fn close_owned(&self, owner: &str) {
        for inst in self.take_owned(owner) {
            inst.shutdown();
        }
    }

    /// Forgets one terminal.
    pub(super) fn remove(&self, id: u32) -> Option<Arc<Inst>> {
        self.map.lock().unwrap().remove(&id).map(|(inst, _)| inst)
    }

    pub(super) fn get(&self, id: u32) -> Result<Arc<Inst>, DeskError> {
        self.map
            .lock()
            .unwrap()
            .get(&id)
            .map(|(inst, _)| inst.clone())
            .ok_or(DeskError::UnknownTerminal)
    }
}
