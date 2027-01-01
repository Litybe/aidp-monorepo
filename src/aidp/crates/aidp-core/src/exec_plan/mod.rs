//! Typed execution plan: what one Workflow pass runs, compiled from a pipeline and a run state.

mod builder;
pub mod refs;

pub use builder::compile_exec_plan;

#[cfg(test)]
#[path = "../../tests/unit/exec_plan_schema_tests.rs"]
mod schema_tests;
#[cfg(test)]
#[path = "../../tests/unit/support/mod.rs"]
pub(crate) mod test_support;
#[cfg(test)]
#[path = "../../tests/unit/exec_plan_tests.rs"]
mod tests;
