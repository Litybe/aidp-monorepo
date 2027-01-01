//! Desk terminals: one alacritty grid per instance, fed by a local PTY (ConPTY) or a daemon-hosted
//! PTY (SSE). The webview only draws the frames pushed through a `Channel` (<= 60/s, only when dirty).
mod child_env;
pub(crate) mod commands;
mod dim;
mod dirty;
mod frame;
mod grid;
mod input_body;
mod inst;
mod keys;
mod meta;
mod opened;
mod proxy;
pub(crate) mod remote;
mod remote_cmd;
mod remote_feed;
mod resize_body;
mod select_kind;
mod select_phase;
pub(crate) mod terms;
mod wire_event;
mod writer;

#[cfg(test)]
#[path = "../../tests/unit/term_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "../../tests/unit/term_wire_tests.rs"]
mod wire_tests;
