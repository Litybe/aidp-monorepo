//! Windows toasts for the events that need the user (a question, a merge approval) or that close a run.
//! Decision is pure (`Notifier::decide`); the toast itself is one hidden PowerShell call (WinRT), no crate.
use crate::api::types::BusEvent;
use serde_json::Value;
use std::collections::VecDeque;

pub const PREF_WAIT: &str = "notify.wait";
pub const PREF_DONE: &str = "notify.done";
/// An event older than this is a replay (reconnect), not news.
const MAX_AGE_MS: f64 = 60_000.0;
const SEEN_CAP: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub key: Option<String>,
    pub what: String,
    /// `false`: the agent waits for the user.
    pub ended: bool,
}

fn text<'a>(e: &'a BusEvent, k: &str) -> Option<&'a str> {
    e.data
        .get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

pub fn classify(e: &BusEvent) -> Option<Note> {
    let key = text(e, "key").or_else(|| text(e, "target")).map(Into::into);
    let (what, ended) = match e.kind.as_str() {
        "session.question" => (
            e.data
                .pointer("/questions/0/question")
                .and_then(Value::as_str)
                .map_or("l'agent pose une question".to_string(), |q| {
                    format!("question : {q}")
                }),
            false,
        ),
        "flow.waiting_you" => (
            match text(e, "kind") {
                Some(k) if k.contains("merge") => "merge à approuver".to_string(),
                Some(k) => format!("réponse attendue ({k})"),
                None => "réponse attendue".to_string(),
            },
            false,
        ),
        "flow.ended" => (
            match text(e, "status")? {
                "done" => "flow terminé",
                "failed" => "flow en échec",
                "escalated" => "flow escaladé : à reprendre",
                _ => return None,
            }
            .to_string(),
            true,
        ),
        "ticket.done" => ("ticket terminé".to_string(), true),
        _ => return None,
    };
    Some(Note { key, what, ended })
}

#[derive(Default)]
pub struct Notifier {
    seen: VecDeque<u64>,
}

impl Notifier {
    /// `focused` and `shown`: the desk window has focus and displays ticket `shown`.
    pub fn decide(
        &mut self,
        e: &BusEvent,
        wait_on: bool,
        done_on: bool,
        now: f64,
        focused: bool,
        shown: Option<&str>,
    ) -> Option<Note> {
        if e.ts > 0.0 && now - e.ts > MAX_AGE_MS {
            return None;
        }
        let note = classify(e)?;
        if self.seen.contains(&e.id) {
            return None;
        }
        if self.seen.len() == SEEN_CAP {
            self.seen.pop_front();
        }
        self.seen.push_back(e.id);
        let on = if note.ended { done_on } else { wait_on };
        let already_there = focused && note.key.is_some() && note.key.as_deref() == shown;
        (on && !already_there).then_some(note)
    }
}

const SCRIPT: &str = r#"$ErrorActionPreference='Stop'
[void][Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument,Windows.Data.Xml.Dom.XmlDocument,ContentType=WindowsRuntime]
$x=New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml('<toast><visual><binding template=''ToastText02''><text id=''1''/><text id=''2''/></binding></visual></toast>')
$n=$x.GetElementsByTagName('text')
$n.Item(0).InnerText=$env:AIDP_T
$n.Item(1).InnerText=$env:AIDP_B
$t=[Windows.UI.Notifications.ToastNotification]::new($x)
$t.Tag=$env:AIDP_G
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show($t)"#;

/// Fire and forget; text travels through the environment, never inside the script. `tag` replaces an older toast.
pub fn toast(title: &str, body: &str, tag: &str) {
    let (title, body) = (title.to_string(), body.to_string());
    let tag: String = tag.chars().take(16).collect();
    std::thread::spawn(move || {
        let mut c = std::process::Command::new("powershell.exe");
        c.args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .env("AIDP_T", title)
            .env("AIDP_B", body)
            .env("AIDP_G", tag);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        let _ = c.status();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ev(id: u64, kind: &str, data: Value) -> BusEvent {
        BusEvent {
            id,
            kind: kind.into(),
            ts: 1000.0,
            data,
        }
    }

    #[test]
    fn classifies() {
        let q = ev(
            1,
            "session.question",
            json!({"target":"GH-1","questions":[{"question":"Quelle branche ?"}]}),
        );
        assert_eq!(
            classify(&q),
            Some(Note {
                key: Some("GH-1".into()),
                what: "question : Quelle branche ?".into(),
                ended: false
            })
        );
        let w = ev(
            2,
            "flow.waiting_you",
            json!({"key":"GH-2","kind":"merge_approval"}),
        );
        assert_eq!(classify(&w).unwrap().what, "merge à approuver");
        let f = ev(3, "flow.ended", json!({"key":"GH-3","status":"failed"}));
        assert_eq!(classify(&f).unwrap().what, "flow en échec");
        let e = ev(4, "flow.ended", json!({"key":"GH-3","status":"escalated"}));
        assert!(classify(&e).unwrap().ended);
        assert_eq!(
            classify(&ev(5, "flow.ended", json!({"key":"K","status":"aborted"}))),
            None
        );
        assert_eq!(classify(&ev(6, "session.turn_end", json!({}))), None);
        assert!(
            classify(&ev(7, "ticket.done", json!({"key":"GH-9"})))
                .unwrap()
                .ended
        );
    }

    #[test]
    fn decides() {
        let mut n = Notifier::default();
        let w = ev(1, "flow.waiting_you", json!({"key":"GH-2","kind":"x"}));
        let d = ev(2, "ticket.done", json!({"key":"GH-2"}));
        assert!(n.decide(&w, true, true, 2000.0, false, None).is_some());
        assert!(
            n.decide(&w, true, true, 2000.0, false, None).is_none(),
            "same id twice"
        );
        assert!(
            n.decide(&d, true, false, 2000.0, false, None).is_none(),
            "done pref off"
        );
        let w2 = ev(3, "flow.waiting_you", json!({"key":"GH-2","kind":"x"}));
        assert!(
            n.decide(&w2, false, true, 2000.0, false, None).is_none(),
            "wait pref off"
        );
        let w3 = ev(4, "flow.waiting_you", json!({"key":"GH-2","kind":"x"}));
        assert!(
            n.decide(&w3, true, true, 2000.0, true, Some("GH-2"))
                .is_none(),
            "focused on it"
        );
        let w4 = ev(5, "flow.waiting_you", json!({"key":"GH-2","kind":"x"}));
        assert!(
            n.decide(&w4, true, true, 2000.0, true, Some("GH-7"))
                .is_some(),
            "focused elsewhere"
        );
        let w5 = ev(6, "flow.waiting_you", json!({"key":"GH-2","kind":"x"}));
        assert!(
            n.decide(&w5, true, true, 1000.0 + MAX_AGE_MS + 1.0, false, None)
                .is_none(),
            "replay"
        );
    }
}
