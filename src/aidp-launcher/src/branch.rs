/// A selectable branch.
#[derive(Clone, PartialEq)]
pub struct Branch {
    pub name: String,
    pub local: bool,
    /// Remote tracking it, `origin` when several do.
    pub remote: Option<String>,
}
