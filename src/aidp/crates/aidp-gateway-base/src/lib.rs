//! What the layers of the gateway daemon share: event bus, identifiers, paths, file store,
//! caches, resident loops and the models more than one of them reads.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod bus;
pub mod hermes_home;
pub mod ids;
pub mod json_store;
pub mod models;
pub mod observability;
pub mod path_segments;
pub mod paths;
pub mod purge_paths;
pub mod query_params;
pub mod request_body;
pub mod retention;
pub mod routes;
pub mod shutdown;
pub mod store;
pub mod swr_cache;
pub mod threads;
pub mod time;
pub mod unity_lock;

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
