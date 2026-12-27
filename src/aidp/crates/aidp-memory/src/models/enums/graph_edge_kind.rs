string_enum!(
    /// How a code symbol depends on another.
    GraphEdgeKind, "graph edge kind", {
        Calls => "calls",
        References => "references",
        Implements => "implements",
        Inherits => "inherits",
        Defines => "defines",
    }
);
