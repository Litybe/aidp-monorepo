use crate::models::native_run_view::NativeRunView;

/// The native runs split by whether they can still change.
#[derive(Debug, Default)]
pub struct UnsettledRuns {
    /// Live and non-final runs, read afresh.
    pub open: Vec<NativeRunView>,
    /// Runs found final for the first time by this listing.
    pub newly_settled: Vec<NativeRunView>,
}
