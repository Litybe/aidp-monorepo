//! The Unity compile gate and the longer wait the doctor may grant one flow run.

use super::actions::{skipped_when_flagged, waiting_when_flagged};
use super::registry::{FlowAction, SubprocessAction};
use aidp_flows::ActionOutcome;
use aidp_gateway_base::models::action_context::ActionContext;
use aidp_gateway_base::models::constants::flow_actions::{VERB_FLOW, VERB_FLOW_UNITY_REFRESH};
use serde_json::Value;
use std::collections::BTreeMap;

use aidp_unity::wait_extensions::UnityWaitExtensions;

/// `unity.refresh`: one compile gate of the open editor, with the wait the flow was granted.
pub struct UnityRefreshAction {
    extensions: std::sync::Arc<UnityWaitExtensions>,
}

impl UnityRefreshAction {
    pub fn new(extensions: std::sync::Arc<UnityWaitExtensions>) -> Self {
        UnityRefreshAction { extensions }
    }
}

impl FlowAction for UnityRefreshAction {
    fn run(&self, context: &ActionContext<'_>, with: &BTreeMap<String, Value>) -> ActionOutcome {
        let multiplier = self.extensions.multiplier(context.key);
        let mut args = vec![VERB_FLOW.to_string(), VERB_FLOW_UNITY_REFRESH.to_string()];
        if multiplier > 1 {
            args.push("--wait-multiplier".to_string());
            args.push(multiplier.to_string());
        }
        let timeout = aidp_core::settings::current()
            .gateway
            .unity_refresh_timeout()
            .saturating_mul(multiplier);
        let gate = SubprocessAction::new(args).timeout(timeout);
        waiting_when_flagged(skipped_when_flagged(gate.run(context, with)))
    }
}
