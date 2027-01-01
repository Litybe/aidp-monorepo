//! The session shared by the CLI providers that run one process per message: a provider brings its
//! [`StdioDialect`] (argv, stdin text, translator, messages), this crate runs the turns.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

mod dialect;
pub mod launch;
pub mod models;
pub mod program;
pub mod streams;
mod turns;

pub use dialect::{StdioDialect, TurnTranslator};
pub use models::exit_signal::ExitSignal;
pub use models::session_messages::SessionMessages;
pub use models::session_setup::SessionSetup;
pub use turns::start_session;
