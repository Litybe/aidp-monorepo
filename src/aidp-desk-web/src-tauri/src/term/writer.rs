use super::remote_cmd::RemoteCmd;
use alacritty_terminal::event::{OnResize, WindowSize};
use alacritty_terminal::event_loop::{EventLoopSender, Msg, Notifier};
use std::borrow::Cow;
use std::sync::mpsc;

#[derive(Clone)]
pub(super) enum Writer {
    Local(EventLoopSender),
    Remote(mpsc::Sender<RemoteCmd>),
}

impl Writer {
    pub(super) fn write(&self, bytes: Vec<u8>) {
        match self {
            Writer::Local(tx) => {
                let _ = tx.send(Msg::Input(Cow::Owned(bytes)));
            }
            Writer::Remote(tx) => {
                let _ = tx.send(RemoteCmd::Input(bytes));
            }
        }
    }

    pub(super) fn resize(&self, cols: u16, rows: u16) {
        match self {
            Writer::Local(tx) => Notifier(tx.clone()).on_resize(window_size(cols, rows)),
            Writer::Remote(tx) => {
                let _ = tx.send(RemoteCmd::Resize(cols, rows));
            }
        }
    }
}

/// The PTY size of a grid, with the nominal cell of 8x16 pixels.
pub(super) fn window_size(cols: u16, rows: u16) -> WindowSize {
    WindowSize {
        num_lines: rows,
        num_cols: cols,
        cell_width: 8,
        cell_height: 16,
    }
}
