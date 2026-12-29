//! The shared [`JsonStore`] of the base layer.

pub use aidp_gateway_base::json_store::JsonStore;

#[cfg(test)]
#[path = "../tests/unit/json_store_tests.rs"]
mod tests;
