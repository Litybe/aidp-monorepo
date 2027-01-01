use serde::Serialize;

aidp_util::string_enum! {
    /// `TraceStep.step`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
    pub enum TraceStepKind {
        Trigger = "trigger",
        Filter = "filter",
        Guardrail = "guardrail",
        Action = "action",
        Delivery = "delivery",
    }
}
