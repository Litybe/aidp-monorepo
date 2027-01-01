//! The ports of the real system, owned together so a caller borrows them as one [`RunPorts`].

use crate::clock::SystemClock;
use crate::cost::PriceTable;
use crate::git::Git;
use crate::id::SystemIdGen;
use crate::models::run_state::RunPorts;
use crate::process_runner::ProcessRunner;
use crate::usage_reader::UsageReader;

/// The real clock and id generator, and the price table read when this is built.
pub struct SystemPorts {
    clock: SystemClock,
    ids: SystemIdGen,
    prices: PriceTable,
}

impl Default for SystemPorts {
    fn default() -> Self {
        SystemPorts {
            clock: SystemClock,
            ids: SystemIdGen,
            prices: PriceTable::from_env_or_embedded(),
        }
    }
}

impl SystemPorts {
    /// These ports with the caller's git, usage reader and process runner.
    pub fn ports<'a>(
        &'a self,
        git: &'a dyn Git,
        usage: &'a dyn UsageReader,
        runner: &'a dyn ProcessRunner,
    ) -> RunPorts<'a> {
        RunPorts {
            clock: &self.clock,
            ids: &self.ids,
            git,
            prices: &self.prices,
            usage,
            runner,
        }
    }
}
