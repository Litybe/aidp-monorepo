//! Undo / redo of reversible app actions (front only): a bounded pair of stacks.
use crate::pages::sessions::MetaPatch;

const MAX: usize = 50;

pub struct Entry<T> {
    pub label: String,
    pub undo: T,
    pub redo: T,
}

pub struct History<T> {
    done: Vec<Entry<T>>,
    undone: Vec<Entry<T>>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        History {
            done: Vec::new(),
            undone: Vec::new(),
        }
    }
}

impl<T: Clone> History<T> {
    /// A new action empties the redo stack.
    pub fn push(&mut self, label: &str, undo: T, redo: T) {
        if self.done.len() == MAX {
            self.done.remove(0);
        }
        self.undone.clear();
        self.done.push(Entry {
            label: label.into(),
            undo,
            redo,
        });
    }
    /// Label and inverse operation of the last action, which moves to the redo stack.
    pub fn undo(&mut self) -> Option<(String, T)> {
        let e = self.done.pop()?;
        let r = (e.label.clone(), e.undo.clone());
        self.undone.push(e);
        Some(r)
    }
    pub fn redo(&mut self) -> Option<(String, T)> {
        let e = self.undone.pop()?;
        let r = (e.label.clone(), e.redo.clone());
        self.done.push(e);
        Some(r)
    }
    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
}

/// What an entry replays.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// One field of the local metadata of a session (the others stay as the user left them).
    Meta(String, MetaPatch),
    /// A daemon POST (flow pause / resume).
    Post(String),
}

/// `/flows/<key>/pause|resume` -> (label, inverse path).
pub fn flow_toggle(path: &str) -> Option<(&'static str, String)> {
    let rest = path.strip_prefix("/flows/")?;
    let (key, verb) = rest.rsplit_once('/')?;
    match verb {
        "pause" => Some(("Pause du flow", format!("/flows/{key}/resume"))),
        "resume" => Some(("Reprise du flow", format!("/flows/{key}/pause"))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_and_clear() {
        let mut h = History::<i32>::default();
        assert!(h.undo().is_none() && h.redo().is_none());
        h.push("a", 1, 2);
        h.push("b", 3, 4);
        assert_eq!(h.undo(), Some(("b".into(), 3)));
        assert_eq!(h.undo(), Some(("a".into(), 1)));
        assert!(!h.can_undo() && h.can_redo());
        assert_eq!(h.redo(), Some(("a".into(), 2)));
        h.push("c", 5, 6);
        assert!(!h.can_redo(), "new action empties redo");
        assert_eq!(h.undo(), Some(("c".into(), 5)));
    }

    #[test]
    fn bounded() {
        let mut h = History::<usize>::default();
        for i in 0..MAX + 10 {
            h.push("x", i, i);
        }
        let mut n = 0;
        let mut last = 0;
        while let Some((_, v)) = h.undo() {
            n += 1;
            last = v;
        }
        assert_eq!((n, last), (MAX, 10), "oldest entries dropped");
    }

    #[test]
    fn flow_paths() {
        assert_eq!(
            flow_toggle("/flows/a%2Fb/pause"),
            Some(("Pause du flow", "/flows/a%2Fb/resume".into()))
        );
        assert_eq!(flow_toggle("/flows/k/resume").unwrap().1, "/flows/k/pause");
        assert!(flow_toggle("/flows/k/abort").is_none());
        assert!(flow_toggle("/tickets/k/pause").is_none());
    }
}
