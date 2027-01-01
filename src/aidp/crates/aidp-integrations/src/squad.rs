//! Squad pull request inbox: repositories, fetch, review state and lanes.
//! Pure classification lives here; caching and HTTP belong to the daemon.

pub mod bots;
pub mod config;
pub mod fetch;
pub mod lane;
pub mod repos;
pub mod review_state;

#[cfg(test)]
#[path = "../tests/unit/squad_test_support.rs"]
pub(crate) mod test_support;
