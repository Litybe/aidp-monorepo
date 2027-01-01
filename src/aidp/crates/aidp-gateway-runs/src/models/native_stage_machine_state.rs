use aidp_gateway_base::models::enums::native_stage_status::NativeStageStatus;

/// The state of the stage machine: the row status and whether a restart already ran it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeStageMachineState {
    pub status: NativeStageStatus,
    pub resumed: bool,
}
