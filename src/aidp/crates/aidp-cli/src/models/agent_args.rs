use super::choices::Choices;
use aidp_agents::RouteKind;

/// `aidp agents route --kind`.
pub const ROUTE_KIND: Choices<RouteKind> = Choices::exact(&[
    (
        "stage",
        "A pipeline stage of a native run",
        RouteKind::Stage,
    ),
    ("session", "A free session", RouteKind::Session),
    (
        "delegation",
        "A task handed to another agent by `aidp agents run`",
        RouteKind::Delegation,
    ),
]);
