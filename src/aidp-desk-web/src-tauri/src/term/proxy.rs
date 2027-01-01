use super::dirty::Dirty;
use super::meta::Meta;
use super::writer::Writer;
use alacritty_terminal::event::{Event, EventListener};
use std::sync::{Arc, Mutex, OnceLock};

pub(super) struct Proxy {
    pub(super) meta: Arc<Mutex<Meta>>,
    pub(super) dirty: Arc<Dirty>,
    pub(super) writer: Arc<OnceLock<Writer>>,
}

impl EventListener for Proxy {
    fn send_event(&self, e: Event) {
        match e {
            Event::Title(t) => {
                if let Ok(mut m) = self.meta.lock() {
                    m.title = Some(t);
                }
            }
            Event::ChildExit(c) => {
                if let Ok(mut m) = self.meta.lock() {
                    m.exit = Some(c);
                }
            }
            Event::Exit => {
                if let Ok(mut m) = self.meta.lock() {
                    m.dead = true;
                }
            }
            // Replies to terminal queries (cursor position...) go back to the child.
            Event::PtyWrite(s) => {
                if let Some(w) = self.writer.get() {
                    w.write(s.into_bytes());
                }
                return;
            }
            Event::Wakeup => {}
            _ => return,
        }
        self.dirty.set();
    }
}
