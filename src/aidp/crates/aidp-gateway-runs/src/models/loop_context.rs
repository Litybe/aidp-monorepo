use aidp_core::models::enums::step::Step;

/// What a loop step of the execution plan runs with.
pub struct LoopContext<'a> {
    pub container: &'a str,
    pub has_condition: bool,
    pub source_stage: Option<&'a str>,
    pub signal: Option<&'a str>,
    pub body_producer: Option<&'a str>,
    pub max: u32,
    pub continue_when_exhausted: bool,
    pub body: &'a [Step],
}
