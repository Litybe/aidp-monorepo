//! The input side of a session launch: prompt building, validation, titles and chain-depth rules.

use super::*;

pub(super) fn build_prompt(req: &StartRequest, engine: &str, generation: &str) -> String {
    if engine == ENGINE_PROMPT {
        return req.prompt.clone().unwrap_or_default().trim().to_string();
    }
    let inputs: BTreeMap<String, String> = req
        .inputs
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .collect();
    let extra = req
        .prompt
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| format!("\n\n{p}"))
        .unwrap_or_default();
    let template = req.template_id.clone().unwrap_or_default();

    if engine == ENGINE_V4 {
        let kv = inputs
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ");
        let kv = if kv.is_empty() {
            String::new()
        } else {
            format!(" {kv}")
        };
        return format!("run pipeline v4 template={template}{kv}{extra}");
    }

    let mut p = format!("/run-pipeline-{generation} {template}");
    if let Some(t) = req
        .target
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        p.push(' ');
        p.push_str(t);
    }
    if !inputs.is_empty() {
        p.push_str(&format!(
            "\n\nPipeline inputs, already decided (pass them as --inputs JSON, do not ask again): {}",
            serde_json::to_string(&inputs).unwrap_or_default()
        ));
    }
    if let Some(path) = req
        .inputs_file
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        p.push_str(&format!(
            "\n\nPipeline inputs, already decided, are in {path} (ASCII-escaped JSON): pass `--inputs-file {path}` to `aidp run start`, do not ask for them again."
        ));
    }
    p.push_str(
        "\nThe template and target above are final: do not ask which template or target to use.",
    );
    p + &extra
}

/// The requested mode, else `default`; a headless launch runs `dontAsk` instead of `default`.
pub(super) fn launch_permission_mode(
    requested: Option<&str>,
    headless: bool,
) -> anyhow::Result<PermissionMode> {
    let requested = match requested.filter(|mode| !mode.is_empty()) {
        Some(mode) => {
            Some(PermissionMode::parse(mode).ok_or_else(|| invalid_permission_mode(mode))?)
        }
        None => None,
    };
    Ok(if headless {
        PermissionMode::headless(requested)
    } else {
        requested.unwrap_or_default()
    })
}

/// First prompt line cut to [`AUTO_TITLE_MAX_CHARS`] characters, or `None` for a blank prompt.
pub(super) fn auto_title(prompt: Option<&str>) -> Option<String> {
    let line = prompt?
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    Some(line.chars().take(AUTO_TITLE_MAX_CHARS).collect())
}

/// The title given on the request, else the one derived from its prompt.
pub(super) fn resolve_title(req: &StartRequest) -> Option<String> {
    req.title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_string)
        .or_else(|| auto_title(req.prompt.as_deref()))
}

/// Attachments of a reply body; empty when the field is missing.
pub(super) fn parse_attachments(body: &Value) -> anyhow::Result<Vec<crate::models::Attachment>> {
    let values: Vec<Value> = match body.get(ATTACHMENTS_FIELD) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(values)) => values.clone(),
        Some(_) => bail!("invalid {ATTACHMENTS_FIELD}: expected an array"),
    };
    crate::attachments::parse_attachments(&values)
        .map_err(|error| anyhow::Error::new(ApiRefusal::from(error)))
}

/// Permission modes a launch may request.
pub const PERMISSION_MODES: &[&str] = &[
    PermissionMode::Default.as_wire_str(),
    PermissionMode::AcceptEdits.as_wire_str(),
    PermissionMode::Bypass.as_wire_str(),
    PermissionMode::Plan.as_wire_str(),
    PermissionMode::Auto.as_wire_str(),
    PermissionMode::DontAsk.as_wire_str(),
];

/// The usual effort levels; a provider may offer others (its catalog lists them).
pub const EFFORTS: &[&str] = &[
    EffortLevel::Low.as_str(),
    EffortLevel::Medium.as_str(),
    EffortLevel::High.as_str(),
    EffortLevel::Xhigh.as_str(),
    EffortLevel::Max.as_str(),
];

/// Reject a `permissionMode` outside [`PERMISSION_MODES`].
pub fn validate_permission_mode(v: &str) -> anyhow::Result<()> {
    match PermissionMode::parse(v) {
        Some(_) => Ok(()),
        None => Err(invalid_permission_mode(v)),
    }
}

pub(super) fn invalid_permission_mode(v: &str) -> anyhow::Error {
    anyhow!(
        "permissionMode must be one of: {} (got {:?})",
        PERMISSION_MODES.join(", "),
        v
    )
}

/// A character allow-list: which levels a model takes is its provider's to say.
pub fn validate_effort(v: &str) -> anyhow::Result<()> {
    if is_safe_identifier(v) {
        return Ok(());
    }
    bail!("effort may only contain letters, digits, '.', '_' and '-' (max 64 chars); got {v:?}")
}

/// A character allow-list rather than an enum, so new model ids keep working.
/// A `:` may join two such parts, as in an OpenAI-compatible router's `auto:smart`.
pub fn validate_model(v: &str) -> anyhow::Result<()> {
    if v.split(MODEL_PART_SEPARATOR).all(is_safe_identifier) {
        return Ok(());
    }
    bail!("model may only contain letters, digits, '.', '_' and '-' (max 64 chars); got {v:?}")
}

/// Hard cap on `contextFrom` chain depth, overridable via
/// `AIDP_MAX_CHAIN_DEPTH` (mirrors `AIDP_MAX_UTILIZATION` in automations.rs).
pub const MAX_CHAIN_DEPTH: u32 = 3;

/// Parse the raw `AIDP_MAX_CHAIN_DEPTH`, falling back to [`MAX_CHAIN_DEPTH`] when unset or invalid.
/// Deterministic seam for tests.
pub(super) fn resolve_cap(raw: Option<String>) -> u32 {
    raw.and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(MAX_CHAIN_DEPTH)
}

/// Effective chain-depth cap: `AIDP_MAX_CHAIN_DEPTH` when parsable, else [`MAX_CHAIN_DEPTH`].
/// Every chain bound must read this, never the bare constant.
pub fn max_chain_depth() -> u32 {
    resolve_cap(std::env::var(MAX_CHAIN_DEPTH_ENV).ok().or_else(|| {
        crate::general_settings::max_chain_depth(&crate::general_settings::stored())
            .map(|depth| depth.to_string())
    }))
}

/// The outcome of admitting (or refusing) a chained launch.
#[derive(Debug, PartialEq)]
pub enum ChainDecision {
    Admit { depth: u32 },
    Cycle(String),
    TooDeep { depth: u32, max: u32 },
}

/// Decide whether a chained launch may proceed; `ancestry` is the parent chain, parent first.
/// Refuses a cycle or a depth over the cap; callers `bail!`.
pub fn decide_chain(child_id: &str, ancestry: &[String], parent_depth: u32) -> ChainDecision {
    if ancestry.iter().any(|id| id == child_id) {
        return ChainDecision::Cycle(child_id.to_string());
    }
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for id in ancestry {
        if !seen.insert(id.as_str()) {
            return ChainDecision::Cycle(id.clone());
        }
    }
    let depth = parent_depth + 1;
    let max = max_chain_depth();
    if depth > max {
        return ChainDecision::TooDeep { depth, max };
    }
    ChainDecision::Admit { depth }
}

/// `requested` wins when `Some`, else the parent's budget cap is inherited.
/// The cap is inherited, not decremented: `cost_usd` is only an estimate.
pub fn inherit_budget(parent: Option<f64>, requested: Option<f64>) -> Option<f64> {
    requested.or(parent)
}
