//! The skeleton the SSE streams share: channel, thread, connect frame and keep-alive ping.

use super::*;

const SSE_CONNECTED: &[u8] = b": connected\n\n";

/// The writing end of one SSE stream.
pub(super) struct SseSink {
    app: Arc<App>,
    tx: SyncSender<Vec<u8>>,
    stream: &'static str,
    session: Option<String>,
    last_write: Instant,
}

impl SseSink {
    /// Sends one frame; false means the stream must end.
    pub(super) fn send(&mut self, frame: Vec<u8>) -> bool {
        self.last_write = Instant::now();
        let session = self.session.as_deref();
        forward_frame(&self.app, &self.tx, frame, self.stream, session)
    }

    /// The first frame of a stream, so `EventSource` fires `open`.
    pub(super) fn connected(&mut self) -> bool {
        self.send(SSE_CONNECTED.to_vec())
    }

    /// Pings a stream that has been silent long enough; false means the stream must end.
    pub(super) fn keep_alive(&mut self) -> bool {
        !ping_due(&self.app, self.last_write.elapsed()) || self.send(sse_ping())
    }
}

/// Runs `body` on its own thread and returns the response body it feeds.
pub(super) fn sse_reader(
    app: &Arc<App>,
    stream: &'static str,
    session: Option<String>,
    body: impl FnOnce(&mut SseSink) + Send + 'static,
) -> ChanReader {
    let (tx, rx) = sync_channel::<Vec<u8>>(SSE_CHANNEL_CAPACITY);
    let mut sink = SseSink {
        app: app.clone(),
        tx,
        stream,
        session,
        last_write: Instant::now(),
    };
    thread::spawn(move || body(&mut sink));
    ChanReader::new(rx)
}
