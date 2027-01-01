//! Names of the pipeline inputs a flow step fills from the ticket it delivers.

/// Input telling a run who publishes its branch.
pub const INPUT_PUBLISH: &str = "publish";
/// `publish` value of a run whose flow publishes the branch: the run commits and never pushes.
pub const PUBLISH_BY_HOST: &str = "host";
/// `with` key of a pipeline step naming the human step whose stored report heads its `prompt`.
pub const WITH_REPORT_FROM: &str = "report_from";
/// Separator between the report and the ticket body in a prompt.
pub const PROMPT_SEPARATOR: &str = "\n\n";
/// Ticket field holding its one-line summary, the demand of a ticket whose note has no body.
pub const TICKET_SUMMARY: &str = "summary";
/// Ticket field carrying the run depth.
pub const TICKET_TRACK: &str = "track";
