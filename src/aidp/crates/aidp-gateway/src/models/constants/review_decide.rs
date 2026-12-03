//! Keys, values and messages of the `review.decide` action.

pub const ACTION_REVIEW_DECIDE: &str = "review.decide";
/// `with` key: the findings, a list or the path of a findings file holding a `findings` list.
pub const WITH_FINDINGS: &str = "findings";
/// Output key of `aidp gh pr-policy` holding the decision table, a map `<category>.<severity>` to `fix`, `ask` or `accept`.
pub const POLICY_DECISIONS_KEY: &str = "decisions";
/// `with` key: the category of the findings that carry none (`spec` for the spec issues).
pub const WITH_DEFAULT_CATEGORY: &str = "category";
pub const OUTPUT_ACTION: &str = "action";
pub const OUTPUT_FIX_IDS: &str = "fix_ids";
pub const OUTPUT_REVIEW: &str = "review";
pub const DECISION_FIX: &str = "fix";
pub const DECISION_ASK: &str = "ask";
pub const DECISION_ACCEPT: &str = "accept";
pub const FINDINGS_LIST_KEY: &str = "findings";
pub const FINDING_ID_KEY: &str = "id";
pub const FINDING_CATEGORY_KEY: &str = "category";
pub const FINDING_SEVERITY_KEY: &str = "severity";
pub const TABLE_KEY_SEPARATOR: char = '.';
pub const FIX_IDS_SEPARATOR: &str = ",";
