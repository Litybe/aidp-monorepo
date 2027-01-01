//! Small functions every crate may use. This crate depends on no other workspace crate.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod ascii_json;
pub mod carried_error;
pub mod confined_file;
pub mod env;
pub mod error_kind;
pub mod file_names;
pub mod first_free;
pub mod fs;
pub mod hash;
pub mod http;
pub mod identifier;
pub mod jaccard;
pub mod join_parts;
pub mod json_merge;
pub mod json_reply;
pub mod names;
pub mod paths;
pub mod pr_reference;
pub mod programs;
pub mod redaction;
pub mod repo_slug;
pub mod slug;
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
