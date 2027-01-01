/// Which human-readable rendering applies to a reply's JSON value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextView {
    Status,
    Sessions,
    Automations,
    Presets,
    Queue,
    Dispatcher,
    StartedSession,
    Raw,
}
