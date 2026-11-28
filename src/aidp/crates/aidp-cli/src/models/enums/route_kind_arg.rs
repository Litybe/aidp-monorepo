use aidp_agents::RouteKind;

/// Launch kind accepted by `aidp agents route --kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum RouteKindArg {
    /// A pipeline stage of a native run.
    Stage,
    /// A free session.
    Session,
    /// A task handed to another agent by `aidp agents run`.
    Delegation,
}

impl RouteKindArg {
    /// The routing kind this argument selects.
    pub fn into_kind(self) -> RouteKind {
        match self {
            RouteKindArg::Stage => RouteKind::Stage,
            RouteKindArg::Session => RouteKind::Session,
            RouteKindArg::Delegation => RouteKind::Delegation,
        }
    }
}
