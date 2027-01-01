//! Small functions every crate may use. This crate depends on no other workspace crate.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod env;
pub mod fs;
pub mod hash;
pub mod identifier;
pub mod names;
pub mod paths;
pub mod programs;
pub mod redaction;
mod string_enum;
pub mod sync;
pub mod text;
pub mod time;
pub mod truth;
pub mod unknown_variant;
pub mod url;

#[cfg(test)]
#[path = "../tests/unit/string_enum_tests.rs"]
mod string_enum_tests;
