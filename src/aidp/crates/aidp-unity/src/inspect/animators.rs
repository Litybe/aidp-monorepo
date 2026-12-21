use super::units::{
    file_id, guid_of, id_of, invalid, parse_doc, read_yaml_asset, split_docs, text_of, vec3,
};
use super::{ProjectIndex, UnityError};
use serde::Serialize;
use serde_yaml::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

const CONTROLLER_EXT: &str = ".controller";
const NO_OBJECT: &str = "0";

#[derive(Debug, Clone, Serialize)]
pub struct AnimatorSummary {
    pub path: String,
    pub guid: String,
    pub name: String,
    pub layer_count: usize,
    pub param_count: usize,
    pub state_count: usize,
    pub transition_count: usize,
    pub orphan_state_count: usize,
    pub missing_motion_count: usize,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnimatorParam {
    pub name: String,
    pub kind: String,
    pub default_float: f64,
    pub default_int: i64,
    pub default_bool: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnimatorCondition {
    pub parameter: String,
    pub mode: String,
    pub threshold: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnimatorTransition {
    pub file_id: String,
    pub src_state: Option<String>,
    pub dst_state: Option<String>,
    pub is_exit: bool,
    pub has_exit_time: bool,
    pub exit_time: f64,
    pub duration: f64,
    pub conditions: Vec<AnimatorCondition>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnimatorState {
    pub file_id: String,
    pub name: String,
    pub speed: f64,
    pub x: f32,
    pub y: f32,
    pub motion_path: Option<String>,
    pub motion_guid: Option<String>,
    pub is_default: bool,
    pub is_orphan: bool,
    pub missing_motion: bool,
    pub transitions: Vec<AnimatorTransition>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnimatorLayer {
    pub name: String,
    pub default_state: Option<String>,
    pub states: Vec<AnimatorState>,
    pub any_state_transitions: Vec<AnimatorTransition>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnimatorIssue {
    pub kind: String,
    pub layer: String,
    pub state: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnimatorDetail {
    pub path: String,
    pub guid: String,
    pub name: String,
    pub parameters: Vec<AnimatorParam>,
    pub layers: Vec<AnimatorLayer>,
    pub issues: Vec<AnimatorIssue>,
}

fn param_kind(code: i64) -> &'static str {
    match code {
        1 => "float",
        3 => "int",
        4 => "bool",
        9 => "trigger",
        _ => "unknown",
    }
}

fn mode_name(code: i64) -> &'static str {
    match code {
        1 => "if",
        2 => "if_not",
        3 => "greater",
        4 => "less",
        6 => "equals",
        7 => "not_equals",
        _ => "unknown",
    }
}

fn num(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn flag_of(value: &Value, key: &str) -> bool {
    value
        .get(key)
        .is_some_and(|v| v.as_bool().unwrap_or_else(|| v.as_i64().unwrap_or(0) != 0))
}

fn refs(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| id_of(item.get("fileID")?))
                .filter(|id| id != NO_OBJECT)
                .collect()
        })
        .unwrap_or_default()
}

fn some_id(value: &Value, key: &str) -> Option<String> {
    file_id(value, key).filter(|id| id != NO_OBJECT)
}

fn parameters(controller: &Value) -> Vec<AnimatorParam> {
    controller
        .get("m_AnimatorParameters")
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .map(|p| AnimatorParam {
                    name: p.get("m_Name").map(text_of).unwrap_or_default(),
                    kind: param_kind(p.get("m_Type").and_then(Value::as_i64).unwrap_or(0))
                        .to_string(),
                    default_float: num(p, "m_DefaultFloat"),
                    default_int: p.get("m_DefaultInt").and_then(Value::as_i64).unwrap_or(0),
                    default_bool: flag_of(p, "m_DefaultBool"),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn transition(id: &str, src: Option<&str>, body: &Value) -> AnimatorTransition {
    let conditions = body
        .get("m_Conditions")
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .map(|c| AnimatorCondition {
                    parameter: c.get("m_ConditionEvent").map(text_of).unwrap_or_default(),
                    mode: mode_name(
                        c.get("m_ConditionMode")
                            .and_then(Value::as_i64)
                            .unwrap_or(0),
                    )
                    .to_string(),
                    threshold: num(c, "m_EventTreshold"),
                })
                .collect()
        })
        .unwrap_or_default();
    AnimatorTransition {
        file_id: id.to_string(),
        src_state: src.map(str::to_string),
        dst_state: some_id(body, "m_DstState"),
        is_exit: flag_of(body, "m_IsExit"),
        has_exit_time: flag_of(body, "m_HasExitTime"),
        exit_time: num(body, "m_ExitTime"),
        duration: num(body, "m_TransitionDuration"),
        conditions,
    }
}

fn transitions_of(
    docs: &HashMap<String, Value>,
    body: &Value,
    key: &str,
    src: Option<&str>,
) -> Vec<AnimatorTransition> {
    refs(body, key)
        .iter()
        .filter_map(|id| Some(transition(id, src, docs.get(id)?)))
        .collect()
}

fn reachable(roots: Vec<String>, edges: &HashMap<String, Vec<String>>) -> HashSet<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<String> = roots.into();
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id.clone()) {
            continue;
        }
        queue.extend(edges.get(&id).cloned().unwrap_or_default());
    }
    seen
}

fn build_layer(
    name: String,
    machine: &Value,
    docs: &HashMap<String, Value>,
    index: &ProjectIndex,
) -> AnimatorLayer {
    let default_state = some_id(machine, "m_DefaultState");
    let any = transitions_of(docs, machine, "m_AnyStateTransitions", None);
    let entry = transitions_of(docs, machine, "m_EntryTransitions", None);
    let mut states: Vec<AnimatorState> = machine
        .get("m_ChildStates")
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .filter_map(|child| {
                    let id = some_id(child, "m_State")?;
                    let body = docs.get(&id)?;
                    let [x, y, _] = vec3(child.get("m_Position"), [0.0; 3]);
                    let motion = body.get("m_Motion");
                    let motion_guid = motion.and_then(guid_of);
                    let motion_path = motion_guid
                        .as_deref()
                        .and_then(|g| index.find_guid(g))
                        .map(|i| index.assets[i].path.clone());
                    let missing_motion = match (&motion_guid, &motion_path) {
                        (Some(_), None) => true,
                        (Some(_), Some(_)) => false,
                        (None, _) => some_id(body, "m_Motion").is_none(),
                    };
                    Some(AnimatorState {
                        name: body.get("m_Name").map(text_of).unwrap_or_default(),
                        speed: body.get("m_Speed").and_then(Value::as_f64).unwrap_or(1.0),
                        x,
                        y,
                        motion_path,
                        motion_guid,
                        is_default: default_state.as_deref() == Some(id.as_str()),
                        is_orphan: false,
                        missing_motion,
                        transitions: transitions_of(docs, body, "m_Transitions", Some(&id)),
                        file_id: id,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let edges: HashMap<String, Vec<String>> = states
        .iter()
        .map(|s| {
            let targets = s.transitions.iter().filter_map(|t| t.dst_state.clone());
            (s.file_id.clone(), targets.collect())
        })
        .collect();
    let roots = default_state
        .iter()
        .cloned()
        .chain(any.iter().chain(&entry).filter_map(|t| t.dst_state.clone()))
        .collect();
    let live = reachable(roots, &edges);
    for state in &mut states {
        state.is_orphan = !live.contains(&state.file_id);
    }
    AnimatorLayer {
        name,
        default_state,
        states,
        any_state_transitions: any,
    }
}

fn find_issues(parameters: &[AnimatorParam], layers: &[AnimatorLayer]) -> Vec<AnimatorIssue> {
    let known: HashSet<&str> = parameters.iter().map(|p| p.name.as_str()).collect();
    let mut issues = Vec::new();
    for layer in layers {
        let mut add = |kind: &str, state: Option<&AnimatorState>, message: String| {
            issues.push(AnimatorIssue {
                kind: kind.to_string(),
                layer: layer.name.clone(),
                state: state.map(|s| s.name.clone()),
                message,
            });
        };
        for state in &layer.states {
            if state.is_orphan {
                add(
                    "orphan_state",
                    Some(state),
                    "unreachable from the default state".into(),
                );
            }
            if state.missing_motion {
                add(
                    "missing_motion",
                    Some(state),
                    "motion clip not found".into(),
                );
            }
            if state.transitions.is_empty() && layer.states.len() > 1 {
                add(
                    "dead_end_state",
                    Some(state),
                    "no outgoing transition".into(),
                );
            }
            for t in &state.transitions {
                for c in t
                    .conditions
                    .iter()
                    .filter(|c| !known.contains(c.parameter.as_str()))
                {
                    add(
                        "unknown_param",
                        Some(state),
                        format!("condition on `{}`", c.parameter),
                    );
                }
            }
        }
        for t in &layer.any_state_transitions {
            for c in t
                .conditions
                .iter()
                .filter(|c| !known.contains(c.parameter.as_str()))
            {
                add(
                    "unknown_param",
                    None,
                    format!("AnyState condition on `{}`", c.parameter),
                );
            }
        }
    }
    issues
}

fn load(root: &Path, index: &ProjectIndex, rel_path: &str) -> Result<AnimatorDetail, UnityError> {
    let text = read_yaml_asset(root, rel_path, CONTROLLER_EXT)?;
    let asset = index
        .find_path(rel_path)
        .map(|i| &index.assets[i])
        .ok_or_else(|| invalid("path", rel_path))?;
    let docs: HashMap<String, Value> = split_docs(&text)
        .iter()
        .filter_map(parse_doc)
        .map(|p| (p.file_id, p.value))
        .collect();
    let controller = split_docs(&text)
        .iter()
        .filter(|d| d.class == 91)
        .find_map(parse_doc)
        .ok_or_else(|| invalid("path", format!("{rel_path} is not an AnimatorController")))?;
    let parameters = parameters(&controller.value);
    let layers: Vec<AnimatorLayer> = controller
        .value
        .get("m_AnimatorLayers")
        .and_then(Value::as_sequence)
        .map(|items| {
            items
                .iter()
                .filter_map(|layer| {
                    let machine = docs.get(&file_id(layer, "m_StateMachine")?)?;
                    let name = layer.get("m_Name").map(text_of).unwrap_or_default();
                    Some(build_layer(name, machine, &docs, index))
                })
                .collect()
        })
        .unwrap_or_default();
    let issues = find_issues(&parameters, &layers);
    Ok(AnimatorDetail {
        path: asset.path.clone(),
        guid: asset.guid.clone(),
        name: controller
            .value
            .get("m_Name")
            .map(text_of)
            .unwrap_or_default(),
        parameters,
        layers,
        issues,
    })
}

/// Every `.controller` under `Assets/` with its counts.
pub fn list_animators_with_index(root: &Path, index: &ProjectIndex) -> Vec<AnimatorSummary> {
    index
        .assets
        .iter()
        .filter(|a| !a.is_dir && a.path.ends_with(CONTROLLER_EXT))
        .filter_map(|asset| {
            let detail = load(root, index, &asset.path).ok()?;
            let count = |kind: &str| detail.issues.iter().filter(|i| i.kind == kind).count();
            Some(AnimatorSummary {
                path: asset.path.clone(),
                guid: asset.guid.clone(),
                name: detail.name.clone(),
                layer_count: detail.layers.len(),
                param_count: detail.parameters.len(),
                state_count: detail.layers.iter().map(|l| l.states.len()).sum(),
                transition_count: detail
                    .layers
                    .iter()
                    .map(|l| {
                        l.any_state_transitions.len()
                            + l.states.iter().map(|s| s.transitions.len()).sum::<usize>()
                    })
                    .sum(),
                orphan_state_count: count("orphan_state"),
                missing_motion_count: count("missing_motion"),
                size_bytes: asset.size,
            })
        })
        .collect()
}

pub fn list_animators(root: &Path) -> Result<Vec<AnimatorSummary>, UnityError> {
    Ok(list_animators_with_index(root, &ProjectIndex::build(root)?))
}

/// States, transitions, parameters and issues of the controller `rel_path`.
pub fn inspect_animator_with_index(
    root: &Path,
    index: &ProjectIndex,
    rel_path: &str,
) -> Result<AnimatorDetail, UnityError> {
    load(root, index, rel_path)
}
