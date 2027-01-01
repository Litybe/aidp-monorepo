use crate::models::flow_process_runner::FlowProcessRunner;
use aidp_core::aidp_binary::AIDP_PROGRAM_NAME as AIDP_PROGRAM;
use aidp_core::{
    models::process::ProcessSpec,
    process_runner::{ProcessRunner, SpawnedChild},
};
use aidp_gateway_sessions::aidp_bin::resolve_aidp_binary;
use aidp_util::env::AIDP_BIN_ENV;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Uses an explicit driver binary, or the running aidp executable when this is the CLI host.
pub fn aidp_program() -> Option<String> {
    let user_bin = std::env::var_os(AIDP_BIN_ENV);
    let overridden = user_bin.is_some();
    let cli_host = std::env::current_exe()
        .ok()
        .filter(|exe| exe.file_stem().and_then(|stem| stem.to_str()) == Some(AIDP_PROGRAM))
        .ok_or_else(|| std::io::ErrorKind::NotFound.into());
    match resolve_aidp_binary(user_bin, cli_host) {
        Ok(binary) => binary.to_str().map(str::to_string),
        Err(error) => {
            if overridden {
                tracing::warn!(%error, "driver binary not usable");
            }
            None
        }
    }
}

impl FlowProcessRunner {
    pub fn new(
        inner: Arc<dyn ProcessRunner>,
        environment: BTreeMap<String, String>,
        aidp_program: Option<String>,
    ) -> Self {
        Self {
            inner,
            environment,
            aidp_program,
        }
    }

    fn contextual_spec(&self, spec: &ProcessSpec) -> ProcessSpec {
        let mut contextual = spec.clone();
        contextual.envs.extend(self.environment.clone());
        if contextual.program == AIDP_PROGRAM {
            if let Some(program) = &self.aidp_program {
                contextual.program.clone_from(program);
            }
        }
        contextual
    }
}

impl ProcessRunner for FlowProcessRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        self.inner.output(&self.contextual_spec(spec))
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.inner.spawn(&self.contextual_spec(spec))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/flow_process_runner_tests.rs"]
mod tests;
