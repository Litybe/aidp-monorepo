use crate::models::enums::fanout_items::FanoutItems;

/// What one intra-stage fan-out asks the emitter to render.
pub(crate) struct FanoutRequest<'a> {
    pub(crate) items: &'a FanoutItems,
    pub(crate) max: u32,
    pub(crate) fold: bool,
    pub(crate) merge_hint: Option<&'a str>,
}
