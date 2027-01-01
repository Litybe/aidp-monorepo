use crate::models::enums::AgentJobPhase;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The two keys a job file holds its phase in: a consumed job is stored as done plus `consumed`.
#[derive(Serialize, Deserialize)]
struct StoredAgentPhase {
    state: AgentJobPhase,
    #[serde(default)]
    consumed: bool,
}

pub(crate) fn serialize<S: Serializer>(
    phase: &AgentJobPhase,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let consumed = *phase == AgentJobPhase::Consumed;
    let state = if consumed {
        AgentJobPhase::Done
    } else {
        *phase
    };
    StoredAgentPhase { state, consumed }.serialize(serializer)
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<AgentJobPhase, D::Error> {
    let stored = StoredAgentPhase::deserialize(deserializer)?;
    Ok(match stored.state {
        AgentJobPhase::Done if stored.consumed => AgentJobPhase::Consumed,
        state => state,
    })
}
