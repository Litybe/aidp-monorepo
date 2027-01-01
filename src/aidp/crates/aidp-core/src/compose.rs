//! Pipeline composition: inline a `type: pipeline` stage by expanding the
//! referenced pipeline's stages into the parent, at init time.
//!
//! Mirrors how `pipeline::flat_stages` already inlines loop bodies — but the
//! stages come from another YAML file. The expansion is purely structural: the
//! result is a single flat `Pipeline` with no `type: pipeline` stages left, so
//! the orchestrator, prompt renderer, scope resolver, topo-sort and
//! `find_stage` all keep operating unchanged. One run, one run-state.
//!
//! Namespacing uses `__` (NOT `.`) because `prompt::eval_expr` splits template
//! expressions on `.` and joins stage names into filesystem paths — a `.` in a
//! stage name would be both misparsed and turned into a nested directory.

use crate::expr::unquoted_chars;
use crate::models::enums::compose_error::ComposeError;
use crate::models::enums::ModelTier;
use crate::{
    models::pipeline::{InputSpec, Pipeline, Stage},
    pipeline::{self, strip_ext},
};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 8;
/// Default ceiling on the total flattened stage count (top-level + loop bodies)
/// after composition. Bounds composition *width*, complementing `MAX_DEPTH`
/// (which bounds nesting). Overridable per pipeline via
/// `settings.max_total_stages`.
pub const DEFAULT_MAX_TOTAL_STAGES: usize = 256;
/// LOC-48: `pub(crate)` (not private) so `workflow_emit::composite_span_len`
/// can recognize a composite's namespaced stages by prefix without
/// hardcoding the separator a second time.
pub(crate) const SEP: &str = "__";

/// A rewrite function applied to the inner text of a `{{ ... }}` span. Returns
/// the full replacement for the entire span (it decides whether to keep the
/// `{{ }}` wrapping), or `None` to leave the span untouched.
type Rewriter<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// (composite name, exposed output) -> (namespaced inner stage, inner output).
type AliasMap = BTreeMap<(String, String), (String, String)>;

/// Resolve a composite stage's `uses:` reference to a pipeline YAML file.
/// Tries, in order: a direct file path, `<root>/<ref>` and `<root>/<ref>.yaml`
/// under each search root, then a match by pipeline `id` via discovery.
pub fn resolve_ref(reference: &str, roots: &[&Path]) -> anyhow::Result<PathBuf> {
    // LOC-27 (7a): a direct path is honoured only when it canonicalizes to a
    // file under one of the composition roots, so an absolute or `../..`
    // reference cannot pull in an arbitrary YAML from elsewhere on disk.
    let direct = Path::new(reference);
    let mut refused_direct = false;
    if direct.is_file() {
        if under_roots(direct, roots) {
            return Ok(direct.to_path_buf());
        }
        refused_direct = true;
    }
    for root in roots {
        let cand = root.join(reference);
        if cand.is_file() && under_roots(&cand, roots) {
            return Ok(cand);
        }
        let cand_yaml = root.join(format!("{reference}.yaml"));
        if cand_yaml.is_file() && under_roots(&cand_yaml, roots) {
            return Ok(cand_yaml);
        }
    }
    let mut id_match_outside_roots = false;
    for (id, path) in pipeline::discover(roots)? {
        if id == reference {
            if under_roots(&path, roots) {
                return Ok(path);
            }
            id_match_outside_roots = true;
        }
    }
    if refused_direct || id_match_outside_roots {
        anyhow::bail!(ComposeError::Invalid(format!("pipeline reference '{reference}' refused: the file lies outside every composition root")));
    }
    anyhow::bail!(ComposeError::Invalid(format!("unknown pipeline reference '{reference}' (not a file, and no discovered pipeline has that id)")))
}

/// True when `path` canonicalizes to a location under one of `roots`
/// (roots canonicalized too; an uncanonicalizable root is skipped).
fn under_roots(path: &Path, roots: &[&Path]) -> bool {
    let Ok(canon) = std::fs::canonicalize(path) else {
        return false;
    };
    roots.iter().any(|root| {
        std::fs::canonicalize(root)
            .map(|r| canon.starts_with(&r))
            .unwrap_or(false)
    })
}

/// Expand all `type: pipeline` stages in `pipe`, returning a flat pipeline with
/// every referenced pipeline inlined and namespaced.
pub fn expand(pipe: &Pipeline, roots: &[&Path]) -> anyhow::Result<Pipeline> {
    let mut visited = vec![pipe.id.clone()];
    let mut mcp = pipe.mcp.clone();
    let (stages, _entries, _aliases) = expand_inner(pipe, roots, &mut visited, 0, &mut mcp)?;
    let mut out = pipe.clone();
    out.mcp = mcp;
    out.stages = stages;
    check_duplicate_names(&out)?;

    // Width guard: a shallow-but-wide composite tree can still explode the flat
    // pipeline even within MAX_DEPTH. Count exactly as `flat_stages` materializes
    // (top-level stages + each loop body's stages).
    let limit = out
        .settings
        .max_total_stages
        .unwrap_or(DEFAULT_MAX_TOTAL_STAGES);
    let total = out.stages.len() + out.stages.iter().map(|s| s.body.len()).sum::<usize>();
    if total > limit {
        anyhow::bail!(ComposeError::Invalid(format!(
            "pipeline '{}': composition expands to {} stages (top-level + loop bodies), exceeding the limit of {} — raise `settings.max_total_stages` if this is intentional",
            out.id, total, limit
        )));
    }
    Ok(out)
}

/// Returns the flattened top-level stage list for `pipe`, with composites
/// inlined and self-healed (needs remapped, output aliases rewritten) at this
/// level, together with the set of names within that list which are `pipe`'s
/// own entry points (its top-level stages with empty `needs`, recursively
/// resolved through any composite entry down to its real, further-nested
/// stage names). A caller that itself embeds `pipe` as a `uses:` child uses
/// this set — NOT `pipe.stages` filtered by empty `needs` — to know which
/// stages in the returned list should inherit the wrapping composite stage's
/// own `needs`/`gate`/`when`, since a raw entry stage that is itself
/// composite never survives expansion under its own name. Loop containers
/// pass through with their bodies intact.
fn expand_inner(
    pipe: &Pipeline,
    roots: &[&Path],
    visited: &mut Vec<String>,
    depth: usize,
    mcp: &mut Vec<String>,
) -> anyhow::Result<(Vec<Stage>, HashSet<String>, AliasMap)> {
    reject_nested_in_loops(pipe)?;

    let mut out: Vec<Stage> = Vec::new();
    // `pipe`'s own entry points, in the namespace of `out` — see the doc
    // comment above for why this can't be recomputed from `pipe.stages` alone
    // once a composite entry's expansion is inlined.
    let mut entries: HashSet<String> = HashSet::new();
    // composite original name -> namespaced terminal stage names
    let mut composite_terminals: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut alias_map = AliasMap::new();

    for s in &pipe.stages {
        if !s.is_composite() {
            if s.needs.is_empty() {
                entries.insert(s.name.clone());
            }
            out.push(s.clone());
            continue;
        }

        // --- composite stage ---
        check_composite_shape(s, visited, depth)?;
        let (child_path, child) = load_child(s, roots)?;
        check_cycle(visited, &child)?;

        let child_roots = child_search_roots(&child_path, roots);
        let child_root_refs: Vec<&Path> = child_roots.iter().map(|p| p.as_path()).collect();

        visited.push(child.id.clone());
        let (child_flat, child_entries, child_aliases) =
            expand_inner(&child, &child_root_refs, visited, depth + 1, mcp)?;
        visited.pop();
        for server in &child.mcp {
            if !mcp.contains(server) {
                mcp.push(server.clone());
            }
        }

        // Validate required child inputs are satisfied by the composite mapping.
        let input_map = build_input_map(s);
        check_child_inputs(s, &child, &input_map)?;

        let mut inlined = rewrite_child_stages(s, &child, &child_flat, &input_map);
        let entry_set = inherit_composite_fields(s, &child_entries, &mut inlined);
        // If `s` itself has no `needs` declared in `pipe`, it is one of
        // `pipe`'s own entry points — and since `s` is composite, its
        // position in `out` is really held by `entry_set` (already
        // namespaced), which the caller one level up must treat as entries.
        if s.needs.is_empty() {
            entries.extend(entry_set.iter().cloned());
        }

        // Record terminals (for downstream `needs: [composite]` remapping).
        // Computed over `child_flat` — the child's fully expanded, internally
        // namespaced stage list — NOT `child.stages`: a raw terminal that is
        // itself composite never survives expansion under its own name, so
        // walking the raw declaration yields a stage that does not exist
        // (mirror of the `entry_set` / `child_entries` treatment on the
        // inbound side).
        composite_terminals.insert(s.name.clone(), namespaced_terminals(&child_flat, &s.name));

        // Record output aliases declared on the composite stage.
        record_output_aliases(s, &inlined, &child_aliases, &mut alias_map)?;

        out.extend(inlined);
    }

    remap_composite_refs(&mut out, &composite_terminals, &alias_map);

    Ok((out, entries, alias_map))
}

/// Refuses a composite or a loop inside a loop body.
fn reject_nested_in_loops(pipe: &Pipeline) -> Result<(), ComposeError> {
    // Reject composites AND nested loops inside loop bodies (unsupported in v1).
    // A nested loop would be silently flattened by the emitter into one-shot
    // calls that never iterate, so fail loud at compose time instead.
    for s in &pipe.stages {
        if s.is_loop() {
            for b in &s.body {
                if b.is_composite() {
                    return Err(ComposeError::Invalid(format!(
                        "pipeline '{}': `type: pipeline` inside a loop body is not supported (stage '{}')",
                        pipe.id, b.name
                    )));
                }
                if b.is_loop() {
                    return Err(ComposeError::Invalid(format!(
                        "pipeline '{}': a `type: loop` nested inside a loop body is not supported (stage '{}') — it would never iterate",
                        pipe.id, b.name
                    )));
                }
            }
        }
    }
    Ok(())
}

/// Refuses the fields a composite stage cannot carry, and nesting past `MAX_DEPTH`.
fn check_composite_shape(s: &Stage, visited: &[String], depth: usize) -> Result<(), ComposeError> {
    if s.agent.is_some() {
        return Err(ComposeError::Invalid(format!(
            "composite stage '{}' must not set 'agent'",
            s.name
        )));
    }
    if !s.skills.is_empty() {
        return Err(ComposeError::Invalid(format!(
            "composite stage '{}' must not set 'skills'",
            s.name
        )));
    }
    if !s.body.is_empty() {
        return Err(ComposeError::Invalid(format!(
            "composite stage '{}' must not set 'body'",
            s.name
        )));
    }
    if depth + 1 > MAX_DEPTH {
        let mut chain = visited.to_vec();
        chain.push(format!("(uses {})", s.uses.clone().unwrap_or_default()));
        return Err(ComposeError::Invalid(format!(
            "composition exceeds max depth {MAX_DEPTH}: {}",
            chain.join(" -> ")
        )));
    }
    Ok(())
}

/// Loads the pipeline the composite stage `uses:`, with the path it was found at.
fn load_child(s: &Stage, roots: &[&Path]) -> Result<(PathBuf, Pipeline), ComposeError> {
    let reference = s.uses.as_deref().ok_or_else(|| {
        ComposeError::Invalid(format!("composite stage '{}' missing 'uses'", s.name))
    })?;
    let child_path = resolve_ref(reference, roots)
        .map_err(|e| ComposeError::Invalid(format!("composite stage '{}': {e}", s.name)))?;
    let child = pipeline::load(&child_path).map_err(|source| ComposeError::Child {
        label: format!(
            "composite stage '{}': uses '{reference}' -> {}",
            s.name,
            child_path.display()
        ),
        source,
    })?;
    Ok((child_path, child))
}

/// Refuses a child already on the composition chain.
fn check_cycle(visited: &[String], child: &Pipeline) -> Result<(), ComposeError> {
    if visited.contains(&child.id) {
        let mut chain = visited.to_vec();
        chain.push(child.id.clone());
        return Err(ComposeError::Invalid(format!(
            "composition cycle detected: {}",
            chain.join(" -> ")
        )));
    }
    Ok(())
}

/// Where the child resolves its own `uses:`.
fn child_search_roots(child_path: &Path, roots: &[&Path]) -> Vec<PathBuf> {
    // Child search roots: the child file's own directory first, then inherited.
    let mut child_roots: Vec<PathBuf> = Vec::new();
    if let Some(p) = child_path.parent() {
        child_roots.push(p.to_path_buf());
    }
    child_roots.extend(roots.iter().map(|p| p.to_path_buf()));
    child_roots
}

/// Refuses a missing required input and an input the child does not declare.
fn check_child_inputs(
    s: &Stage,
    child: &Pipeline,
    input_map: &BTreeMap<String, String>,
) -> Result<(), ComposeError> {
    for (k, spec) in &child.inputs {
        if spec.required && !input_map.contains_key(k) && spec.default.is_none() {
            return Err(ComposeError::Invalid(format!(
                "composite stage '{}' (uses '{}'): required input '{}' not provided via with:/inputs:",
                s.name, child.id, k
            )));
        }
    }
    // Reject inputs the child does NOT declare — these are silently dropped
    // today (the root cause of the dev-composed `axes` drift), so fail loud.
    for k in input_map.keys() {
        if !child.inputs.contains_key(k) {
            return Err(ComposeError::Invalid(format!(
                "composite stage '{}' (uses '{}'): input '{}' is not declared by the referenced pipeline",
                s.name, child.id, k
            )));
        }
    }
    Ok(())
}

/// The child's stages namespaced under the composite stage, their references and inputs bound.
fn rewrite_child_stages(
    s: &Stage,
    child: &Pipeline,
    child_flat: &[Stage],
    input_map: &BTreeMap<String, String>,
) -> Vec<Stage> {
    // The set of stage names defined inside the child (top-level + bodies),
    // used to decide which `stages.X` refs to namespace.
    let child_names: HashSet<String> = child_flat
        .iter()
        .flat_map(|st| {
            let mut v = vec![st.name.clone()];
            v.extend(st.body.iter().map(|b| b.name.clone()));
            v
        })
        .collect();

    let ns = s.name.clone();
    let child_inputs = child.inputs.clone();
    // Carry the child's own settings so a reused sub-pipeline's
    // `{{ settings.X }}` (e.g. a loop's max_correction_iterations) binds to
    // the child's value, not the parent's (WI-P0-4).
    let child_settings = child.settings.clone();
    let rewriter: Box<Rewriter> = Box::new(|expr: &str| {
        child_expr_rewrite(
            expr,
            &ns,
            &child_names,
            input_map,
            &child_inputs,
            &child_settings,
        )
    });

    // Namespace + rewrite every child stage.
    let mut inlined: Vec<Stage> = child_flat
        .iter()
        .map(|cs| rewrite_child_stage(cs, &s.name, s.model, rewriter.as_ref()))
        .collect();
    for st in &mut inlined {
        if st.is_loop() && st.max_iterations.is_none() {
            st.max_iterations = Some(serde_yaml::Value::from(
                child.settings.max_correction_iterations,
            ));
        }
        bind_skills_by(st, input_map, &child.inputs);
    }
    inlined
}

/// Carries the composite stage's `needs`, gate and `when` onto the inlined stages; returns the entry names.
fn inherit_composite_fields(
    s: &Stage,
    child_entries: &HashSet<String>,
    inlined: &mut [Stage],
) -> HashSet<String> {
    // Entry stages (the child's own real entry points, resolved through
    // any further nesting via `child_entries` — NOT `child.stages`
    // filtered by empty `needs`, which only holds if the child's entry is
    // not itself composite) inherit the composite stage's needs / gate /
    // when.
    let entry_set: HashSet<String> = child_entries
        .iter()
        .map(|e| format!("{}{SEP}{}", s.name, e))
        .collect();
    let gate_truthy = s.declares_gate();
    for st in inlined {
        // LOC-51: the composite's `when:` reaches EVERY inlined stage, not
        // just the entries — a skipped `needs` does not skip its successor,
        // so a non-entry stage (e.g. `review__review`) would otherwise run.
        // Loop bodies follow their container.
        if let Some(w) = &s.when {
            st.composite_when.push(w.clone());
        }
        if entry_set.contains(&st.name) {
            st.needs = s.needs.clone();
            // Unconditional overwrite (not `if st.composite_entry.is_none()`):
            // a doubly-composite entry was already stamped by the recursive
            // call that produced `child_flat`, and this outer level's stamp
            // must win — one Workflow-pass boundary per top-level `uses:`,
            // not per nesting level.
            st.composite_entry = Some(s.name.clone());
            if gate_truthy && st.gate.is_none() {
                st.gate = s.gate.clone();
            }
            if st.when.is_none() {
                st.when = s.when.clone();
            }
        }
    }
    entry_set
}

/// Self-heal pass of one level: points references to composites at their inlined stages.
fn remap_composite_refs(
    out: &mut [Stage],
    composite_terminals: &BTreeMap<String, Vec<String>>,
    alias_map: &AliasMap,
) {
    if !composite_terminals.is_empty() {
        for st in out.iter_mut() {
            remap_stage_refs(st, composite_terminals);
            for b in &mut st.body {
                remap_stage_refs(b, composite_terminals);
            }
        }
    }
    if !alias_map.is_empty() {
        let alias_rewriter: Box<Rewriter> =
            Box::new(|expr: &str| alias_expr_rewrite(expr, alias_map));
        for st in out.iter_mut() {
            apply_templates(st, alias_rewriter.as_ref());
            for b in &mut st.body {
                apply_templates(b, alias_rewriter.as_ref());
            }
        }
    }
}

/// Build the composite stage's input mapping: `inputs` first, then `with`
/// overriding. Values are stringified parent-context expressions/literals.
fn build_input_map(s: &Stage) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for (k, v) in &s.inputs {
        m.insert(k.clone(), yaml_scalar_to_string(v));
    }
    for (k, v) in &s.with {
        m.insert(k.clone(), yaml_scalar_to_string(v));
    }
    m
}

/// Substitutes `inputs.K` with the parent mapping or child default (empty when unbound, never the
/// parent's input of the same name), and namespaces `stages.X` refs to inner stages.
fn child_expr_rewrite(
    expr: &str,
    ns: &str,
    child_names: &HashSet<String>,
    input_map: &BTreeMap<String, String>,
    child_inputs: &BTreeMap<String, InputSpec>,
    child_settings: &crate::models::pipeline::Settings,
) -> Option<String> {
    if !is_bare_ref(expr) {
        return rewrite_refs(expr, |parts| match parts {
            ["inputs", k, rest @ ..] => {
                let Some(bound) = bound_input(k, input_map, child_inputs) else {
                    return child_inputs.contains_key(*k).then(|| "null".to_string());
                };
                let operand = as_operand(&bound)?;
                if rest.is_empty() {
                    return Some(operand);
                }
                (bound.trim_start().starts_with("{{") && !operand.contains('|'))
                    .then(|| format!("{operand}.{}", rest.join(".")))
            }
            ["settings", k] => as_operand(&child_setting_literal(child_settings, k)?),
            ["stages", st, ..] if child_names.contains(*st) => {
                Some(format!("stages.{ns}{SEP}{}", parts[1..].join(".")))
            }
            _ => None,
        });
    }
    let parts: Vec<&str> = expr.split('.').map(str::trim).collect();
    match parts.as_slice() {
        ["inputs", k] => bound_input(k, input_map, child_inputs)
            .or_else(|| child_inputs.contains_key(*k).then(String::new)),
        // Bind the child's own settings for its inlined stages; an unknown key
        // falls through (None) to be resolved against the parent at runtime.
        ["settings", k] => child_setting_literal(child_settings, k),
        ["stages", st, rest @ ..] if child_names.contains(*st) => {
            let mut segs = vec![format!("{st}")];
            segs.extend(rest.iter().map(|r| r.to_string()));
            // namespace only the stage segment
            segs[0] = format!("{ns}{SEP}{st}");
            Some(format!("{{{{ stages.{} }}}}", segs.join(".")))
        }
        _ => None,
    }
}

/// The value a composite gives a child input: its own mapping, else the child's default.
fn bound_input(
    name: &str,
    input_map: &BTreeMap<String, String>,
    child_inputs: &BTreeMap<String, InputSpec>,
) -> Option<String> {
    input_map.get(name).cloned().or_else(|| {
        child_inputs
            .get(name)
            .and_then(|spec| spec.default.as_ref())
            .map(yaml_scalar_to_string)
    })
}

/// The `X` of a value that is `{{ inputs.X }}`, filtered or not.
fn referenced_input(value: &str) -> Option<&str> {
    let inner = value.trim().strip_prefix("{{")?.strip_suffix("}}")?;
    let head = inner.split('|').next()?.trim();
    head.strip_prefix("inputs.")
        .filter(|name| name.chars().all(|c| is_ref_char(c) && c != '.'))
}

/// Points a child's `skills_by` at what the composite binds, since init only reads the parent's inputs.
fn bind_skills_by(
    stage: &mut Stage,
    input_map: &BTreeMap<String, String>,
    child_inputs: &BTreeMap<String, InputSpec>,
) {
    for body in &mut stage.body {
        bind_skills_by(body, input_map, child_inputs);
    }
    let Some(mut skills_by) = stage.skills_by.take() else {
        return;
    };
    if !child_inputs.contains_key(&skills_by.input) {
        stage.skills_by = Some(skills_by);
        return;
    }
    let bound = bound_input(&skills_by.input, input_map, child_inputs);
    if let Some(parent) = bound.as_deref().and_then(referenced_input) {
        skills_by.input = parent.to_string();
        stage.skills_by = Some(skills_by);
    } else {
        let literal = bound.filter(|value| !value.contains("{{"));
        stage.skills = skills_by.resolve(&stage.skills, literal.as_deref());
    }
}

fn is_ref_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.')
}

/// Whether `expr` is one dotted reference rather than an expression around references.
fn is_bare_ref(expr: &str) -> bool {
    expr.split('.')
        .all(|part| part.trim().chars().all(is_ref_char))
}

/// Rewrites through `f` each dotted reference found outside quotes in a compound expression.
fn rewrite_refs(expr: &str, f: impl Fn(&[&str]) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut copied = 0;
    for (i, c) in unquoted_chars(expr) {
        if i < copied || !c.is_alphabetic() || expr[..i].ends_with(is_ref_char) {
            continue;
        }
        let end = expr[i..]
            .find(|c| !is_ref_char(c))
            .map_or(expr.len(), |len| i + len);
        let parts: Vec<&str> = expr[i..end].split('.').collect();
        if let Some(replacement) = f(&parts) {
            out.push_str(&expr[copied..i]);
            out.push_str(&replacement);
            copied = end;
        }
    }
    (copied > 0).then(|| {
        out.push_str(&expr[copied..]);
        format!("{{{{ {out} }}}}")
    })
}

/// The text standing for a bound value inside a compound expression; `None` if it cannot be one operand.
fn as_operand(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if let Some(inner) = trimmed
        .strip_prefix("{{")
        .and_then(|rest| rest.strip_suffix("}}"))
    {
        let inner = inner.trim();
        let head = inner.split('|').next().unwrap_or(inner).trim();
        return (!inner.contains("{{") && is_bare_ref(head)).then(|| inner.to_string());
    }
    if trimmed.contains("{{") {
        return None;
    }
    if matches!(trimmed, "true" | "false" | "null") || trimmed.parse::<f64>().is_ok() {
        return Some(trimmed.to_string());
    }
    ['\'', '"']
        .into_iter()
        .find(|quote| !value.contains(*quote))
        .map(|quote| format!("{quote}{value}{quote}"))
}

/// Resolve `settings.<k>` against the child pipeline's own settings to a scalar
/// literal; `None` leaves the reference to the parent.
fn child_setting_literal(settings: &crate::models::pipeline::Settings, k: &str) -> Option<String> {
    settings.value(k).map(|value| yaml_scalar_to_string(&value))
}

/// Rewrite a sibling reference to a composite stage's aliased output, e.g.
/// `stages.qa.outputs.report` -> `stages.qa__scan.outputs.report`.
fn alias_expr_rewrite(
    expr: &str,
    alias_map: &BTreeMap<(String, String), (String, String)>,
) -> Option<String> {
    let aliased = |parts: &[&str]| match parts {
        ["stages", comp, "outputs", out, rest @ ..] => {
            let key = (comp.to_string(), out.to_string());
            alias_map.get(&key).map(|(stage, inner_out)| {
                let mut tail = vec![stage.clone(), "outputs".to_string(), inner_out.clone()];
                tail.extend(rest.iter().map(|r| r.to_string()));
                format!("stages.{}", tail.join("."))
            })
        }
        _ => None,
    };
    if !is_bare_ref(expr) {
        return rewrite_refs(expr, aliased);
    }
    let parts: Vec<&str> = expr.split('.').map(str::trim).collect();
    aliased(&parts).map(|reference| format!("{{{{ {reference} }}}}"))
}

/// F-5 (Lot 3, Capitalisation): checklist of every `Stage` field that
/// references a stage name — split across the two functions below because
/// they are two DIFFERENT encodings of the same idea (a bare stage-name list
/// vs. an embedded handlebars span), not two arbitrarily duplicated
/// functions, so they must NOT be merged. Any new field of either kind must
/// be added to both this list and its matching function:
///
///   encoding "bare name"        (namespaced here, in `rewrite_child_stage`)
///     - `needs`
///     - `merge_findings.from`
///   encoding "handlebars span"  (`{{ stages.<name>.* }}`, namespaced in
///                                `apply_templates` via `expr::rewrite_spans`)
///     - `fan_out.from`
///     - `plan_tasks.from`
///
/// Namespace a child stage: rename it and its needs, inherit the composite
/// model as a default, rewrite its template fields, and recurse into its body.
fn rewrite_child_stage(
    cs: &Stage,
    ns: &str,
    composite_model: Option<ModelTier>,
    f: &Rewriter,
) -> Stage {
    let mut out = cs.clone();
    out.name = format!("{ns}{SEP}{}", cs.name);
    out.needs = cs.needs.iter().map(|n| format!("{ns}{SEP}{n}")).collect();
    // C6 (Lot 3, Capitalisation): `merge_findings.from` names producer stages
    // the same way `needs` does (bare stage names, not a handlebars ref), so it
    // must be namespaced the same way or composition leaves it pointing at a
    // pre-composition stage name that no longer exists in the composed graph.
    if let Some(mf) = &mut out.merge_findings {
        mf.from = mf.from.iter().map(|n| format!("{ns}{SEP}{n}")).collect();
    }
    if out.model.is_none() {
        out.model = composite_model;
    }
    apply_templates(&mut out, f);
    out.body = cs
        .body
        .iter()
        .map(|b| rewrite_child_stage(b, ns, composite_model, f))
        .collect();
    out
}

/// Apply the rewriter to every templated field of a stage (not its body — the
/// caller recurses into bodies via `rewrite_child_stage`).
fn apply_templates(s: &mut Stage, f: &Rewriter) {
    for v in s.inputs.values_mut() {
        *v = rewrite_value(v, f);
    }
    for v in s.with.values_mut() {
        *v = rewrite_value(v, f);
    }
    if let Some(w) = s.when.take() {
        s.when = Some(rewrite_condition(&w, f));
    }
    s.composite_when = s
        .composite_when
        .iter()
        .map(|w| rewrite_condition(w, f))
        .collect();
    if let Some(g) = s.gate.take() {
        s.gate = Some(rewrite_condition(&g, f));
    }
    if let Some(mi) = s.max_iterations.take() {
        s.max_iterations = Some(rewrite_value(&mi, f));
    }
    s.outputs = s.outputs.iter().map(|o| rewrite_value(o, f)).collect();
    // A dynamic fan-out's `from: {{ stages.<producer>.signals.<prop> }}` must be
    // namespaced along with the producer stage, or the emitter can't resolve it.
    if let Some(fo) = &mut s.fan_out {
        if let Some(from) = fo.from.take() {
            fo.from = Some(crate::expr::rewrite_spans(&from, f));
        }
    }
    // Same for a plan-driven stage's `from: {{ stages.<planner>.outputs.<name> }}`:
    // the producer is namespaced by composition, so the ref must follow or the
    // emitter cannot locate plan.json.
    if let Some(pt) = &mut s.plan_tasks {
        pt.from = crate::expr::rewrite_spans(&pt.from, f);
    }
    if let Some(sc) = &mut s.scope {
        sc.allowed = rewrite_str_vec(&sc.allowed, f);
        sc.denied = rewrite_str_vec(&sc.denied, f);
        sc.writes = rewrite_str_vec(&sc.writes, f);
        sc.reads = rewrite_str_vec(&sc.reads, f);
    }
}

/// A condition emptied by an unbound input stays false instead of being unreadable.
fn rewrite_condition(v: &serde_yaml::Value, f: &Rewriter) -> serde_yaml::Value {
    match rewrite_value(v, f) {
        serde_yaml::Value::String(s) if s.is_empty() => serde_yaml::Value::from("false"),
        other => other,
    }
}

fn rewrite_str_vec(v: &[String], f: &Rewriter) -> Vec<String> {
    v.iter().map(|s| crate::expr::rewrite_spans(s, f)).collect()
}

/// Recursively rewrite template spans inside a YAML value.
fn rewrite_value(v: &serde_yaml::Value, f: &Rewriter) -> serde_yaml::Value {
    match v {
        serde_yaml::Value::String(s) => serde_yaml::Value::String(crate::expr::rewrite_spans(s, f)),
        serde_yaml::Value::Sequence(seq) => {
            serde_yaml::Value::Sequence(seq.iter().map(|e| rewrite_value(e, f)).collect())
        }
        serde_yaml::Value::Mapping(m) => {
            let mut out = serde_yaml::Mapping::new();
            for (k, val) in m {
                out.insert(k.clone(), rewrite_value(val, f));
            }
            serde_yaml::Value::Mapping(out)
        }
        other => other.clone(),
    }
}

/// Terminal top-level stages of a child pipeline (no other top-level stage
/// needs them), namespaced. Loop containers never reach `success`, so a
/// terminal loop is replaced by its body terminals.
///
/// `stages` must be the child's ALREADY-EXPANDED stage list (`child_flat`),
/// never its raw declarations: only there is the needs graph complete and are
/// nested composites resolved down to the real stage names that survive
/// expansion.
fn namespaced_terminals(stages: &[Stage], ns: &str) -> Vec<String> {
    let needed: HashSet<&str> = stages
        .iter()
        .flat_map(|s| s.needs.iter().map(|n| n.as_str()))
        .collect();
    let mut terms = Vec::new();
    for s in stages {
        if needed.contains(s.name.as_str()) {
            continue;
        }
        if s.is_loop() {
            for bt in body_terminals(&s.body) {
                terms.push(format!("{ns}{SEP}{bt}"));
            }
        } else {
            terms.push(format!("{ns}{SEP}{}", s.name));
        }
    }
    terms
}

fn body_terminals(body: &[Stage]) -> Vec<String> {
    let needed: HashSet<&str> = body
        .iter()
        .flat_map(|s| s.needs.iter().map(|n| n.as_str()))
        .collect();
    body.iter()
        .filter(|s| !needed.contains(s.name.as_str()) && !s.is_loop())
        .map(|s| s.name.clone())
        .collect()
}

/// Repoints the stage lists naming a composite, `needs` and `merge_findings.from`, to its sinks.
fn remap_stage_refs(stage: &mut Stage, map: &BTreeMap<String, Vec<String>>) {
    remap_needs(&mut stage.needs, map);
    if let Some(merge) = &mut stage.merge_findings {
        remap_needs(&mut merge.from, map);
    }
}

fn remap_needs(needs: &mut Vec<String>, map: &BTreeMap<String, Vec<String>>) {
    let mut new: Vec<String> = Vec::new();
    for n in needs.iter() {
        match map.get(n) {
            Some(terms) => {
                for t in terms {
                    if !new.contains(t) {
                        new.push(t.clone());
                    }
                }
            }
            None => {
                if !new.contains(n) {
                    new.push(n.clone());
                }
            }
        }
    }
    *needs = new;
}

/// Record output aliases declared on a composite stage so sibling references
/// `{{ stages.<composite>.outputs.<name> }}` can be rewritten to the inner
/// namespaced stage output.
fn record_output_aliases(
    s: &Stage,
    inlined: &[Stage],
    child_aliases: &AliasMap,
    alias_map: &mut AliasMap,
) -> anyhow::Result<()> {
    let nested = |stage: &str, out: &str| (format!("{}{SEP}{stage}", s.name), out.to_string());
    for o in &s.outputs {
        match o {
            serde_yaml::Value::String(name) => {
                // Alias to the inner stage that declares an output with this name.
                let target = strip_ext(name);
                let mut inner = find_declaring_stage(name, inlined, &s.name).map_err(|e| {
                    anyhow::anyhow!(ComposeError::Invalid(format!(
                        "composite stage '{}': output '{}': {e}",
                        s.name, name
                    )))
                })?;
                if inner.is_none() {
                    let mut hits = child_aliases
                        .iter()
                        .filter(|((_, exposed), _)| *exposed == target)
                        .map(|(_, (stage, out))| nested(stage, out));
                    inner = hits.next().filter(|_| hits.next().is_none());
                }
                let inner = inner.ok_or_else(|| {
                    anyhow::anyhow!(ComposeError::Invalid(format!(
                        "composite stage '{}': output '{}' is not declared by exactly one inner stage",
                        s.name, name
                    )))
                })?;
                alias_map.insert((s.name.clone(), target), inner);
            }
            serde_yaml::Value::Mapping(m) => {
                let from = m
                    .get(serde_yaml::Value::String("from".into()))
                    .and_then(|v| v.as_str());
                let declared = m
                    .get(serde_yaml::Value::String("name".into()))
                    .and_then(|v| v.as_str());
                if let Some(from) = from {
                    let (inner_stage, inner_out) = from.split_once('.').ok_or_else(|| {
                        anyhow::anyhow!(ComposeError::Invalid(format!(
                            "composite stage '{}': output `from: {}` must be `<stage>.<output>`",
                            s.name, from
                        )))
                    })?;
                    let inner_out = strip_ext(inner_out);
                    let namespaced = format!("{}{SEP}{inner_stage}", s.name);
                    let is_inlined = inlined.iter().any(|st| {
                        st.name == namespaced || st.body.iter().any(|b| b.name == namespaced)
                    });
                    let target = if let Some((stage, out)) =
                        child_aliases.get(&(inner_stage.to_string(), inner_out.clone()))
                    {
                        nested(stage, out)
                    } else if is_inlined {
                        (namespaced, inner_out.clone())
                    } else {
                        let prefix = format!("{namespaced}{SEP}");
                        let within: Vec<Stage> = inlined
                            .iter()
                            .filter(|st| st.name.starts_with(&prefix))
                            .cloned()
                            .collect();
                        find_declaring_stage(&inner_out, &within, &s.name)?.ok_or_else(|| {
                            anyhow::anyhow!(ComposeError::Invalid(format!(
                                "composite stage '{}': output `from: {}` references unknown inner stage '{}'",
                                s.name, from, inner_stage
                            )))
                        })?
                    };
                    let exposed = declared.map(strip_ext).unwrap_or(inner_out);
                    alias_map.insert((s.name.clone(), exposed), target);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Find the (already namespaced) inner stage declaring `output_name`. Errors if
/// more than one inner stage declares it (ambiguous).
fn find_declaring_stage(
    output_name: &str,
    inlined: &[Stage],
    _ns: &str,
) -> anyhow::Result<Option<(String, String)>> {
    let target = strip_ext(output_name);
    let mut hits: Vec<String> = Vec::new();
    for st in inlined {
        if st.output_names().contains(&target) {
            hits.push(st.name.clone());
        }
        for b in &st.body {
            if b.output_names().contains(&target) {
                hits.push(b.name.clone());
            }
        }
    }
    match hits.len() {
        0 => Ok(None),
        1 => Ok(Some((hits.remove(0), target))),
        _ => anyhow::bail!(ComposeError::Invalid(format!(
            "ambiguous output '{output_name}' declared by multiple inner stages: {}",
            hits.join(", ")
        ))),
    }
}

fn yaml_scalar_to_string(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::String(s) => s.clone(),
        other => serde_yaml::to_string(other)
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| format!("{other:?}")),
    }
}

/// Bail if any stage name (top-level or body) appears more than once.
fn check_duplicate_names(pipe: &Pipeline) -> anyhow::Result<()> {
    let mut seen: HashSet<&str> = HashSet::new();
    for s in &pipe.stages {
        if !seen.insert(s.name.as_str()) {
            anyhow::bail!(ComposeError::Invalid(format!(
                "duplicate stage name after expansion: '{}'",
                s.name
            )));
        }
        for b in &s.body {
            if !seen.insert(b.name.as_str()) {
                anyhow::bail!(ComposeError::Invalid(format!(
                    "duplicate stage name after expansion: '{}'",
                    b.name
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/compose_core_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/compose_tests.rs"]
mod composition_tests;
