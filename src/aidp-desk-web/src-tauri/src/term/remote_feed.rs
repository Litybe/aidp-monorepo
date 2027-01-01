use super::dirty::Dirty;
use super::input_body::InputBody;
use super::meta::Meta;
use super::proxy::Proxy;
use super::remote;
use super::remote_cmd::RemoteCmd;
use super::resize_body::ResizeBody;
use crate::desk_error::DeskError;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::vte::ansi;
use alacritty_terminal::Term;
use std::io::{BufRead, BufReader, ErrorKind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// Consecutive 5 s read timeouts (~30 s) after which a remote stream is reopened.
const STREAM_SILENCE_READS: u32 = 6;

/// Posts the pending keystrokes and size; both are tried, the first failure is returned.
pub(super) fn post_batch(
    api: &remote::Api,
    id: &str,
    input: &[u8],
    size: Option<(u16, u16)>,
) -> Result<(), DeskError> {
    let mut sent = Ok(());
    if !input.is_empty() {
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD.encode(input);
        let body = serde_json::to_value(InputBody { b64 })?;
        sent = api
            .call("POST", &format!("/terminals/{id}/input"), Some(&body))
            .map(drop);
    }
    if let Some((cols, rows)) = size {
        let body = serde_json::to_value(ResizeBody { cols, rows })?;
        let resized = api
            .call("POST", &format!("/terminals/{id}/resize"), Some(&body))
            .map(drop);
        sent = sent.and(resized);
    }
    sent
}

/// Shows a failed send in the next frames; a later success clears it.
pub(super) fn record_send(meta: &Mutex<Meta>, dirty: &Dirty, sent: Result<(), DeskError>) {
    let lost = sent.err().map(|error| error.to_string());
    if let Ok(mut m) = meta.lock() {
        if m.lost != lost {
            m.lost = lost;
            dirty.set();
        }
    }
}

/// Writer: consecutive keystrokes become a single POST.
pub(super) fn spawn_writer(
    rx: mpsc::Receiver<RemoteCmd>,
    api: remote::Api,
    id: String,
    meta: Arc<Mutex<Meta>>,
    dirty: Arc<Dirty>,
) {
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let (mut buf, mut size) = (Vec::new(), None);
            let mut take = |c: RemoteCmd| match c {
                RemoteCmd::Input(b) => buf.extend_from_slice(&b),
                RemoteCmd::Resize(c, r) => size = Some((c, r)),
            };
            take(first);
            while let Ok(next) = rx.try_recv() {
                take(next);
            }
            record_send(&meta, &dirty, post_batch(&api, &id, &buf, size));
        }
    });
}

/// Reader: SSE chunks -> ANSI processor; reconnects until stopped or the child exits.
pub(super) fn spawn_reader(
    api: remote::Api,
    id: String,
    term: Arc<FairMutex<Term<Proxy>>>,
    meta: Arc<Mutex<Meta>>,
    dirty: Arc<Dirty>,
    stop: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let fatal = |meta: &Mutex<Meta>| {
            if let Ok(mut m) = meta.lock() {
                m.dead = true;
            }
            dirty.set();
        };
        // The daemon replays the scrollback on every subscription.
        while !stop.load(Ordering::Relaxed) {
            let stream = match api.open_stream(&format!("/terminals/{id}/stream")) {
                Ok(s) => s,
                Err(remote::StreamErr::Fatal) => return fatal(&meta),
                Err(remote::StreamErr::Retry) => {
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
            };
            let mut proc: ansi::Processor = ansi::Processor::new();
            ansi::Handler::reset_state(&mut *term.lock());
            dirty.set();
            let mut reader = BufReader::new(stream);
            let (mut parser, mut line) = (remote::SseParser::default(), String::new());
            let mut timeouts = 0u32;
            while !stop.load(Ordering::Relaxed) {
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {
                        // The daemon pings every <= 25 s: ~30 s of silence is a dead link.
                        timeouts += 1;
                        if timeouts >= STREAM_SILENCE_READS {
                            break;
                        }
                        continue;
                    }
                    Err(_) => break,
                    Ok(_) => timeouts = 0,
                }
                let payload = parser.push_line(&line);
                line.clear();
                match payload.as_deref().and_then(remote::parse_event) {
                    Some(remote::Ev::Data(bytes)) => {
                        proc.advance(&mut *term.lock(), &bytes);
                        dirty.set();
                    }
                    Some(remote::Ev::Exit(code)) => {
                        if let Ok(mut m) = meta.lock() {
                            m.exit = code;
                            m.dead = true;
                        }
                        dirty.set();
                        return;
                    }
                    None => {}
                }
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}
