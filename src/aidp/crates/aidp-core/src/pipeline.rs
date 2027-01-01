//! Pipeline YAML loader, schema validation, topo-sort.

use crate::models::constants::run_inputs::{INPUT_JIRA_KEY, INPUT_JIRA_KEYS, INPUT_TARGET};
use crate::models::enums::pipeline_error::PipelineError;
use aidp_util::fs::{read_text_capped, ReadCappedError};
use once_cell::sync::Lazy;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::graph;
use crate::json_schema::CompiledSchema;
use crate::models::enums::input_kind::InputKind;
use crate::models::enums::AgentRole;

const STAGE_TYPE_LOOP: &str = "loop";
const STAGE_TYPE_PIPELINE: &str = "pipeline";
const OUTPUT_NAME_KEY: &str = "name";
const RESEARCH_NAME_MARKERS: &[&str] = &["discover", "study", "explore", "research"];

pub use crate::models::pipeline::{
    FanOutSpec, InputSpec, KnowledgeLayer, KnowledgeSpec, MergeFindingsSpec, Pipeline, Placement,
    PlanTasksSpec, ScopeSpec, Settings, SkillsBy, Stage, ToolsSpec,
};

impl Stage {
    pub fn is_loop(&self) -> bool {
        self.r#type.as_deref() == Some(STAGE_TYPE_LOOP)
    }

    /// The role this stage runs as, `Executor` when it names none.
    pub fn agent_role(&self) -> AgentRole {
        self.agent
            .as_deref()
            .map_or(AgentRole::Executor, AgentRole::parse)
    }

    /// True when this stage references another pipeline (`type: pipeline`).
    pub fn is_composite(&self) -> bool {
        self.r#type.as_deref() == Some(STAGE_TYPE_PIPELINE)
    }

    /// Neither a loop nor a composite: a stage an agent runs by itself.
    pub fn is_plain_agent(&self) -> bool {
        !self.is_loop() && !self.is_composite()
    }

    /// True when `gate:` is present and neither `false` nor `null`.
    pub fn declares_gate(&self) -> bool {
        match &self.gate {
            None | Some(serde_yaml::Value::Null) => false,
            Some(serde_yaml::Value::Bool(declared)) => *declared,
            Some(_) => true,
        }
    }

    /// A read-only research stage, detected by agent `analyzer` or a
    /// discover/study/explore/research name. Containers never qualify.
    pub fn is_research(&self) -> bool {
        if !self.is_plain_agent() {
            return false;
        }
        if self.agent_role() == AgentRole::Analyzer {
            return true;
        }
        let name = self.name.to_ascii_lowercase();
        RESEARCH_NAME_MARKERS
            .iter()
            .any(|marker| name.contains(marker))
    }

    /// The knowledge layer this stage curates, or `None` when it documents no
    /// project knowledge at all. Containers never qualify.
    pub fn knowledge_layer(&self) -> Option<KnowledgeLayer> {
        if !self.is_plain_agent() {
            return None;
        }
        self.knowledge.as_ref().and_then(|k| k.layer())
    }

    /// True when this stage documents the project itself (see [`Stage::knowledge`]).
    /// Containers never qualify.
    pub fn is_knowledge(&self) -> bool {
        self.knowledge_layer().is_some()
    }

    /// Where this stage's artefacts live: project knowledge, ticket research
    /// or this run's own folder, in that precedence order.
    pub fn placement(&self) -> Placement {
        match self.knowledge_layer() {
            Some(KnowledgeLayer::Feature) => Placement::KnowledgeFeature,
            Some(_) => Placement::Knowledge,
            None if self.is_research() => Placement::Ticket,
            None => Placement::Run,
        }
    }

    /// Extension-stripped output names, the key `{{ stages.S.outputs.NAME }}` uses.
    /// Use [`Stage::declared_outputs`] when the filename matters.
    pub fn output_names(&self) -> Vec<String> {
        self.declared_outputs()
            .iter()
            .map(|raw| strip_ext(raw))
            .collect()
    }

    /// The declared output artifacts as written, with their extension
    /// (`changed-files.json`, `plan.md`).
    pub fn declared_outputs(&self) -> Vec<String> {
        self.outputs
            .iter()
            .filter_map(|v| match v {
                serde_yaml::Value::String(s) => Some(s.clone()),
                serde_yaml::Value::Mapping(m) => m
                    .get(serde_yaml::Value::String(OUTPUT_NAME_KEY.into()))
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
                _ => None,
            })
            .collect()
    }

    /// The declared filename whose extension-stripped name is `name`.
    /// First match wins.
    pub fn declared_filename(&self, name: &str) -> Option<String> {
        self.declared_outputs()
            .into_iter()
            .find(|raw| strip_ext(raw) == name)
    }
}

pub(crate) fn strip_ext(s: &str) -> String {
    match s.rsplit_once('.') {
        Some((n, _)) => n.to_string(),
        None => s.to_string(),
    }
}

const SCHEMA: &str = include_str!("../../../schema/pipeline.schema.json");

/// Largest pipeline YAML `load` accepts, refused before any YAML parsing.
pub const MAX_PIPELINE_BYTES: u64 = 1024 * 1024;

/// Read at most `cap` bytes of `path`; a larger file is an error naming the cap.
fn read_capped(path: &Path, cap: u64) -> anyhow::Result<String> {
    read_text_capped(path, cap).map_err(|error| match error {
        ReadCappedError::TooLarge => {
            anyhow::anyhow!(PipelineError::Invalid(format!(
                "pipeline {} exceeds the {cap}-byte limit",
                path.display()
            )))
        }
        ReadCappedError::Io(error) => error.into(),
    })
}

pub fn load(path: &Path) -> anyhow::Result<Pipeline> {
    let s = read_capped(path, MAX_PIPELINE_BYTES).map_err(|source| PipelineError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    parse(&s).map_err(|source| {
        PipelineError::Parse {
            path: path.to_path_buf(),
            source,
        }
        .into()
    })
}

/// Parses bounded YAML with the same schema checks used for files.
pub fn parse(text: &str) -> anyhow::Result<Pipeline> {
    if text.len() as u64 > MAX_PIPELINE_BYTES {
        anyhow::bail!(PipelineError::Invalid(format!(
            "pipeline exceeds the {MAX_PIPELINE_BYTES}-byte limit"
        )));
    }
    let raw: serde_yaml::Value = serde_yaml::from_str(text)?;
    let json: serde_json::Value = serde_json::to_value(&raw)?;
    validate_json(&json)?;
    let p: Pipeline = serde_yaml::from_value(raw)?;
    check_defaults_allowed(&p)?;
    Ok(p)
}

/// A default outside its input's `values` would fail every run that omits the input: refuse it at load.
fn check_defaults_allowed(p: &Pipeline) -> anyhow::Result<()> {
    for (k, spec) in &p.inputs {
        if let Some(d) = spec.default.as_ref().and_then(|d| d.as_str()) {
            if !spec.values.is_empty() && !spec.values.iter().any(|v| v == d) {
                anyhow::bail!(PipelineError::Invalid(format!(
                    "pipeline '{}': input '{}' default '{}' is not one of the allowed values: {}",
                    p.id,
                    k,
                    d,
                    spec.values.join(", ")
                )));
            }
        }
    }
    Ok(())
}

/// Compiled schema, built at most once per process (compilation is the expensive part of every
/// [`load`] call).
static COMPILED_SCHEMA: Lazy<CompiledSchema> = Lazy::new(|| {
    CompiledSchema::draft7(SCHEMA).unwrap_or_else(|e| panic!("pipeline schema compile: {e}"))
});

fn validate_json(instance: &serde_json::Value) -> anyhow::Result<()> {
    if let Err(msgs) = COMPILED_SCHEMA.violations(instance) {
        anyhow::bail!(PipelineError::Invalid(format!(
            "schema violations:\n  {}",
            msgs.join("\n  ")
        )));
    }
    Ok(())
}

/// Flatten loop bodies so topo-sort treats nested stages as members of the
/// loop's parent layer (the loop name itself stays as the visible node).
pub fn flat_stages(p: &Pipeline) -> Vec<&Stage> {
    let mut out = Vec::new();
    for s in &p.stages {
        out.push(s);
        if s.is_loop() {
            for b in &s.body {
                out.push(b);
            }
        }
    }
    out
}

/// Topo-sort returning parallel layers, each runnable concurrently.
/// Also checks every loop stage's `body` graph for cycles and unresolved deps.
pub fn topo_sort(p: &Pipeline) -> anyhow::Result<Vec<Vec<String>>> {
    let layers = stage_layers(&p.stages, &HashSet::new()).map_err(|stuck| {
        anyhow::anyhow!(PipelineError::Invalid(format!(
            "cycle or unresolved dep among: {stuck:?}"
        )))
    })?;
    let top_level: HashSet<&str> = p.stages.iter().map(|s| s.name.as_str()).collect();
    for stage in p.stages.iter().filter(|s| s.is_loop()) {
        stage_layers(&stage.body, &top_level).map_err(|stuck| {
            anyhow::anyhow!(PipelineError::Invalid(format!(
                "loop {}: cycle or unresolved dep among: {stuck:?}",
                stage.name
            )))
        })?;
    }
    Ok(layers
        .iter()
        .map(|layer| layer.iter().map(|&i| p.stages[i].name.clone()).collect())
        .collect())
}

/// Layers `stages` by `needs`, `outer` names being already done. The error names the stages no
/// layer can hold, a repeated name among them.
fn stage_layers<'a>(
    stages: &'a [Stage],
    outer: &HashSet<&str>,
) -> Result<Vec<Vec<usize>>, Vec<&'a str>> {
    let never = stages.len();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (i, stage) in stages.iter().enumerate() {
        index.entry(stage.name.as_str()).or_insert(i);
    }
    let deps: Vec<Vec<usize>> = stages
        .iter()
        .enumerate()
        .map(|(i, stage)| {
            if index.get(stage.name.as_str()) != Some(&i) {
                return vec![never];
            }
            stage
                .needs
                .iter()
                .filter_map(|need| match index.get(need.as_str()) {
                    Some(&dep) => Some(dep),
                    None if outer.contains(need.as_str()) => None,
                    None => Some(never),
                })
                .collect()
        })
        .collect();
    graph::layers(&deps).map_err(|cycle| {
        cycle
            .stuck
            .iter()
            .map(|&i| stages[i].name.as_str())
            .collect()
    })
}

pub fn find_stage<'a>(p: &'a Pipeline, name: &str) -> Option<&'a Stage> {
    flat_stages(p).into_iter().find(|stage| stage.name == name)
}

/// Search roots used to resolve a composite stage's `uses:` reference,
/// in order: sibling directory, skill `templates/`, project-local flow.
pub fn discovery_roots(workspace_root: &Path, pipeline_path: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(parent) = pipeline_path.parent() {
        if !parent.as_os_str().is_empty() {
            roots.push(parent.to_path_buf());
        }
    }
    if let Some(root) = crate::skills::skill_root() {
        roots.push(root.join("templates"));
    }
    roots.push(workspace_root.join(aidp_util::names::PROJECT_FLOW_DIR));
    roots
}

/// A directory whose pipelines are archived: kept by explicit path only,
/// excluded from id discovery.
pub const ARCHIVE_DIR: &str = "legacy";

/// A directory of ticket flow definitions: they carry an `id` but no stages,
/// so they are never pipelines.
pub const FLOWS_DIR: &str = "flows";

/// Whether `path` sits inside an [`ARCHIVE_DIR`] or [`FLOWS_DIR`] directory.
pub fn is_archived(path: &Path) -> bool {
    path.components().any(|c| {
        c.as_os_str().eq_ignore_ascii_case(ARCHIVE_DIR)
            || c.as_os_str().eq_ignore_ascii_case(FLOWS_DIR)
    })
}

/// Discovers pipelines in `templates/` and `<repo>/.aidp/pipeline/flow/`,
/// skipping anything under a `legacy/` or `flows/` directory.
pub fn discover(roots: &[&Path]) -> anyhow::Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    for root in roots {
        if !root.exists() {
            continue;
        }
        for e in walkdir::WalkDir::new(root)
            .max_depth(3)
            .into_iter()
            .filter_map(|entry| {
                entry
                    .inspect_err(|error| tracing::warn!(%error, "pipeline folder not read"))
                    .ok()
            })
        {
            if e.path()
                .strip_prefix(root)
                .map(is_archived)
                .unwrap_or(false)
            {
                continue;
            }
            if e.path().extension().map(|x| x == "yaml").unwrap_or(false) {
                match declared_id(e.path()) {
                    Ok(Some(id)) => out.push((id, e.path().to_path_buf())),
                    Ok(None) => {}
                    Err(error) => tracing::warn!(
                        error = %format!("{error:#}"),
                        path = %e.path().display(),
                        "pipeline left out of discovery"
                    ),
                }
            }
        }
    }
    Ok(out)
}

/// The `id:` of the YAML file at `path`; `None` when it declares none.
fn declared_id(path: &Path) -> anyhow::Result<Option<String>> {
    let text = read_capped(path, MAX_PIPELINE_BYTES)?;
    let document: serde_yaml::Value = serde_yaml::from_str(&text)?;
    Ok(document
        .get("id")
        .and_then(|id| id.as_str())
        .map(str::to_string))
}

/// Validates and normalizes the inputs a driver passes to `run init` against
/// the pipeline's `inputs:` contract: defaults, aliases, required, allowed values.
pub fn validate_inputs(
    pipe: &Pipeline,
    provided: &BTreeMap<String, serde_json::Value>,
) -> anyhow::Result<BTreeMap<String, serde_json::Value>> {
    let mut warnings = Vec::new();
    validate_inputs_collect(pipe, provided, &mut warnings)
}

/// Same contract as [`validate_inputs`], but pushes a warning message (rather
/// than printing it) for each provided input the pipeline does not declare.
pub fn validate_inputs_collect(
    pipe: &Pipeline,
    provided: &BTreeMap<String, serde_json::Value>,
    warnings: &mut Vec<String>,
) -> anyhow::Result<BTreeMap<String, serde_json::Value>> {
    let mut out = provided.clone();

    for (k, spec) in &pipe.inputs {
        if !out.contains_key(k) {
            if let Some(def) = &spec.default {
                let json = serde_json::to_value(def).map_err(|e| {
                    anyhow::anyhow!(PipelineError::Invalid(format!(
                        "input '{}': invalid default: {}",
                        k, e
                    )))
                })?;
                out.insert(k.clone(), json);
            }
        }
    }

    let prompt_driven = out.get("prompt").is_some_and(aidp_util::truth::is_truthy);
    for (k, spec) in &pipe.inputs {
        if spec.kind != InputKind::List {
            continue;
        }
        let empty = match out.get(k) {
            None => true,
            Some(serde_json::Value::Array(a)) => a.is_empty(),
            Some(_) => false,
        };
        if !empty {
            continue;
        }
        let explicit = if k == INPUT_JIRA_KEYS {
            Some(INPUT_JIRA_KEY)
        } else {
            None
        };
        let generic = if prompt_driven {
            None
        } else {
            Some(INPUT_TARGET)
        };
        for candidate in explicit.into_iter().chain(generic) {
            if let Some(v) = out.get(candidate).cloned() {
                out.insert(k.clone(), serde_json::Value::Array(vec![v]));
                break;
            }
        }
    }

    for (k, spec) in &pipe.inputs {
        if spec.required && !out.contains_key(k) && spec.default.is_none() {
            anyhow::bail!(PipelineError::Invalid(format!(
                "pipeline '{}': required input '{}' not provided ({})",
                pipe.id, k, spec.description
            )));
        }
    }

    for (k, spec) in &pipe.inputs {
        if spec.values.is_empty() {
            continue;
        }
        if let Some(v) = out.get(k) {
            if let Some(s) = v.as_str() {
                if !spec.values.iter().any(|allowed| allowed == s) {
                    anyhow::bail!(PipelineError::Invalid(format!(
                        "pipeline '{}': input '{}' value '{}' is not one of the allowed values: {}",
                        pipe.id,
                        k,
                        s,
                        spec.values.join(", ")
                    )));
                }
            }
        }
    }

    for k in out.keys() {
        if k == INPUT_TARGET || k == INPUT_JIRA_KEY {
            continue;
        }
        if !pipe.inputs.contains_key(k) {
            warnings.push(format!(
                "warning: pipeline '{}': input '{}' is not declared by this pipeline",
                pipe.id, k
            ));
        }
    }

    Ok(out)
}

#[cfg(test)]
#[path = "../tests/unit/pipeline_inline_tests.rs"]
mod pipeline_inline_tests;

#[cfg(test)]
#[path = "../tests/unit/pipeline_tests.rs"]
mod pipeline_tests;
