use serde::Serialize;
use std::collections::BTreeMap;

/// What a trace step shows: header names only, never header values or command arguments.
#[derive(Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum TraceData {
    Launch {
        project_id: String,
        template_id: String,
        target: Option<String>,
        inputs: Option<BTreeMap<String, String>>,
    },
    Prompt {
        prompt: String,
    },
    Command {
        program: String,
        cwd: Option<String>,
        arg_count: usize,
    },
    Webhook {
        url: String,
        method: String,
        header_names: Vec<String>,
    },
    Delivery {
        url: String,
        outcome: String,
    },
}
