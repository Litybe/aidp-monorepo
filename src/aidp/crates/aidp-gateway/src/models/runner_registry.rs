use super::runner_registration::RunnerRegistration;

/// The runners the gateway can launch, one registration per runner.
#[derive(Clone, Default)]
pub struct RunnerRegistry {
    pub(crate) registrations: Vec<RunnerRegistration>,
}
