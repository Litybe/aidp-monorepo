use crate::models::constants::native_reject::{NATIVE_RUN_ILLEGAL_CODE, NATIVE_RUN_TERMINAL_CODE};

/// Why the run machine refused an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMachineReject {
    /// The run is already in a final status.
    Terminal,
    /// The event is not allowed from this non-final status.
    Illegal,
}

impl RunMachineReject {
    /// The stable machine code of the refusal.
    pub const fn code(self) -> &'static str {
        match self {
            RunMachineReject::Terminal => NATIVE_RUN_TERMINAL_CODE,
            RunMachineReject::Illegal => NATIVE_RUN_ILLEGAL_CODE,
        }
    }
}
