//! The Gemini CLI provider: argv, env, one-prompt turns and the stream translator behind `aidp-agents`.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod gemini_catalog;
pub mod gemini_events;
pub mod gemini_launch;
pub mod gemini_program;
pub mod gemini_provider;
mod gemini_turns;
pub mod models;

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
