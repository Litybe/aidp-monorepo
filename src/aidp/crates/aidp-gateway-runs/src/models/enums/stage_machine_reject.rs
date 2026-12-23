use crate::models::constants::native_reject::NATIVE_STAGE_ILLEGAL_CODE;

/// Why the stage machine refused an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageMachineReject {
    /// The event is not allowed from this status.
    Illegal,
}

impl StageMachineReject {
    /// The stable machine code of the refusal.
    pub const fn code(self) -> &'static str {
        match self {
            StageMachineReject::Illegal => NATIVE_STAGE_ILLEGAL_CODE,
        }
    }
}
