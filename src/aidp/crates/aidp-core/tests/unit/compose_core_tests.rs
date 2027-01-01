#[test]
fn it_resolve_ref_refuses_absolute_path_outside_roots() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let yaml = outside.path().join("evil.yaml");
    std::fs::write(
        &yaml,
        "version: 5
id: evil
stages: []
",
    )
    .unwrap();
    let reference = yaml.to_string_lossy().to_string();
    let err = resolve_ref(&reference, &[root.path()]).unwrap_err();
    assert!(err.to_string().contains(&reference), "{err}");
}

#[test]
fn it_resolve_ref_accepts_relative_ref_inside_root() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("child.yaml"),
        "version: 5
id: child
stages: []
",
    )
    .unwrap();
    let got = resolve_ref("child", &[root.path()]).unwrap();
    assert!(got.ends_with("child.yaml"));
    let abs = root.path().join("child.yaml");
    let got = resolve_ref(&abs.to_string_lossy(), &[root.path()]).unwrap();
    assert_eq!(got, abs);
}

#[test]
fn it_resolve_ref_refuses_id_match_via_symlink_outside_roots() {
    // A symlinked YAML *inside* a composition root, whose `id:` matches the
    // reference, must not resolve via the pipeline::discover ID-match path
    // when it canonicalizes to a location outside every root.
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let real = outside.path().join("evil.yaml");
    std::fs::write(
        &real,
        "version: 5
id: evil-id
stages: []
",
    )
    .unwrap();
    let link = root.path().join("evil-link.yaml");
    #[cfg(unix)]
    let symlinked = std::os::unix::fs::symlink(&real, &link).is_ok();
    #[cfg(windows)]
    let symlinked = std::os::windows::fs::symlink_file(&real, &link).is_ok();
    #[cfg(not(any(unix, windows)))]
    let symlinked = false;
    if !symlinked {
        // Unprivileged environment (common on Windows without dev mode /
        // admin rights) — symlink creation itself failed, nothing to test.
        return;
    }
    let err = resolve_ref("evil-id", &[root.path()]).unwrap_err();
    assert!(err.to_string().contains("refused"), "{err}");
}
use super::*;
use crate::pipeline;

fn templates_dir() -> PathBuf {
    aidp_testkit::fixtures::templates_dir()
}

fn tmp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aidp-compose-{}-{}", tag, std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn stage<'a>(p: &'a Pipeline, name: &str) -> &'a Stage {
    p.stages
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("missing stage {name}"))
}

fn input_str(s: &Stage, key: &str) -> String {
    match s.inputs.get(key) {
        Some(serde_yaml::Value::String(v)) => v.clone(),
        other => panic!("input {key} not a string: {other:?}"),
    }
}

#[test]
fn it_expand_dev_composed_inlines_audit() {
    let tpl = templates_dir();
    let pipe = pipeline::load(&tpl.join("dev-composed.yaml")).unwrap();
    let roots = [tpl.as_path()];
    let eff = expand(&pipe, &roots).unwrap();

    let names: Vec<&str> = eff.stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            // `dev-composed` is plan-driven now: its implementation stage is
            // `implement` (compiled from plan.json), not the old `code` fan-out.
            "prepare_branch",
            // Prompt mode's demand stage: it turns the free text into the
            // requirements note `plan` reads. Guarded on `inputs.prompt`, so a
            // Jira run drops it at compile time — it is listed here because
            // `expand` runs before any `when:` is evaluated.
            "discover_prompt",
            "plan",
            "implement",
            "qa__explore",
            "qa__dim_correctness",
            "qa__dim_security",
            "qa__dim_perf",
            "qa__dim_maintainability",
            "qa__verify",
            "qa__report",
            "pr"
        ]
    );

    // No composites remain.
    assert!(eff.stages.iter().all(|s| !s.is_composite()));

    // Entry of the child inherits the composite's needs.
    assert_eq!(stage(&eff, "qa__explore").needs, vec!["implement"]);
    // Internal child needs are namespaced.
    assert_eq!(
        stage(&eff, "qa__dim_correctness").needs,
        vec!["qa__explore"]
    );
    assert_eq!(
        stage(&eff, "qa__verify").needs,
        vec![
            "qa__dim_correctness",
            "qa__dim_security",
            "qa__dim_perf",
            "qa__dim_maintainability"
        ]
    );
    assert_eq!(stage(&eff, "qa__report").needs, vec!["qa__verify"]);
    // Downstream `needs: [qa]` remapped to the child terminal.
    assert_eq!(stage(&eff, "pr").needs, vec!["qa__report"]);

    // Child input mapped to a parent expression stays a parent-context ref.
    assert_eq!(
        input_str(stage(&eff, "qa__explore"), "path"),
        "{{ inputs.target_path }}"
    );
    // Sibling reference to the composite output is rewritten via the alias.
    assert_eq!(
        input_str(stage(&eff, "pr"), "audit_report"),
        "{{ stages.qa__report.outputs.audit-report }}"
    );

    // find_stage + topo_sort operate on namespaced names.
    assert!(pipeline::find_stage(&eff, "qa__report").is_some());
    let layers = pipeline::topo_sort(&eff).unwrap();
    assert!(layers.iter().flatten().any(|n| n == "qa__report"));
}

// A composite entry stage that is itself composite (`type: pipeline`) must
// not swallow an outer composite's `needs`: the real, doubly-namespaced
// entry stage has to inherit it transitively. `templates/dev.yaml`
// composes `discover` (`needs: [prepare_branch]`, uses `dev-discovery`),
// whose own first stage `knowledge` is itself composite (`uses:
// knowledge-read`, no `needs:` declared — an entry of `dev-discovery`),
// which composes the single stage `knowledge_read`. Before the fix,
// `entry_set` was computed from `child.stages` (the child's raw,
// unexpanded declarations) using each raw stage's own name — but a raw
// entry that is itself composite never survives expansion under that
// name, so the match silently failed and `discover__knowledge__knowledge_read`
// ended up with `needs: []`, free to dispatch before `prepare_branch`.
#[test]
fn it_triple_nested_composite_propagates_needs_to_the_real_entry() {
    let tpl = templates_dir();
    let pipe = pipeline::load(&tpl.join("dev.yaml")).unwrap();
    let eff = expand(&pipe, &[tpl.as_path()]).unwrap();

    assert_eq!(
        stage(&eff, "discover__knowledge__knowledge_read").needs,
        vec!["prepare_branch"]
    );
}

// Mirror of `triple_nested_composite_propagates_needs_to_the_real_entry`
// for the TERMINAL / outbound side. A downstream `needs: [<composite>]`
// is remapped to that composite's terminal stages — but when the child's
// own sink stage is ITSELF composite, the raw declaration names a stage
// that never survives expansion. `namespaced_terminals` has no branch for
// `is_composite()` (only for `is_loop()`), so walking `child.stages`
// emitted `<ns>__<raw sink name>` — a phantom. Walking the expanded
// `child_flat` yields the real, doubly-namespaced sink instead.
#[test]
fn it_nested_composite_terminal_remaps_downstream_needs_to_the_real_sink() {
    let dir = tmp_dir("nestedterm");
    // 3 levels: outer -> mid (uses inner as its own sink) -> inner.
    std::fs::write(
        dir.join("inner.yaml"),
        "version: 5
id: inner
stages:
  - { name: i_first, agent: executor }
  - { name: i_last, agent: executor, needs: [i_first] }
",
    )
    .unwrap();
    std::fs::write(
        dir.join("mid.yaml"),
        "version: 5
id: mid
stages:
  - { name: m_first, agent: executor }
  - { name: m_sink, type: pipeline, uses: inner, needs: [m_first] }
",
    )
    .unwrap();
    std::fs::write(
        dir.join("outer.yaml"),
        "version: 5
id: outer
stages:
  - { name: c, type: pipeline, uses: mid }
  - { name: after, agent: executor, needs: [c] }
",
    )
    .unwrap();

    let pipe = pipeline::load(&dir.join("outer.yaml")).unwrap();
    let eff = expand(&pipe, &[dir.as_path()]).unwrap();

    // The real sink is doubly namespaced; `c__m_sink` never exists.
    let names: Vec<&str> = eff.stages.iter().map(|s| s.name.as_str()).collect();
    assert!(
        names.contains(&"c__m_sink__i_last"),
        "expected the doubly-namespaced sink, got: {names:?}"
    );
    assert!(!names.contains(&"c__m_sink"), "got: {names:?}");

    assert_eq!(stage(&eff, "after").needs, vec!["c__m_sink__i_last"]);
    // And the whole thing must actually topo-sort.
    pipeline::topo_sort(&eff).expect("expanded pipeline must topo-sort");
}

// The 7 real templates that compose `dev-discovery` — whose own sink
// stage `knowledge_sync` is composite (`uses: knowledge-update`, itself a
// 2-stage pipeline sinking on `knowledge_feature_update`) — used to have
// their downstream `needs: [discover]` remapped to the phantom
// `discover__knowledge_sync`, so `topo_sort` failed and the downstream
// stage silently lost its "## Upstream outputs" prompt section.
#[test]
fn it_templates_composing_dev_discovery_topo_sort() {
    let tpl = templates_dir();
    for id in [
        "dev",
        "dev-angular",
        "dev-csharp",
        "dev-csharp-cheat-stack",
        "dev-lambda-ts",
        "dev-lambda-tsgit",
        "test-csharp",
    ] {
        let pipe = pipeline::load(&tpl.join(format!("{id}.yaml"))).unwrap();
        let eff = expand(&pipe, &[tpl.as_path()]).unwrap();

        let names: Vec<&str> = eff.stages.iter().map(|s| s.name.as_str()).collect();
        assert!(
            names.contains(&"discover__knowledge_sync__knowledge_feature_update"),
            "{id}: expected the real dev-discovery sink, got: {names:?}"
        );
        assert!(
            !names.contains(&"discover__knowledge_sync"),
            "{id}: phantom composite stage survived expansion: {names:?}"
        );
        // Every `needs` entry must name a stage that actually exists.
        for st in &eff.stages {
            for n in &st.needs {
                assert!(
                    names.contains(&n.as_str()),
                    "{id}: stage '{}' needs unknown stage '{n}'",
                    st.name
                );
            }
        }
        pipeline::topo_sort(&eff)
            .unwrap_or_else(|e| panic!("{id}: topo_sort must succeed, got: {e}"));

        // The real symptom was not the topo error (run.rs degrades to an
        // empty plan on it) but the downstream stage silently losing its
        // "## Upstream outputs" prompt section: workflow_emit emits
        // `up({needs})` verbatim from this list, and `up()` no-ops on a
        // name absent from `results`. So assert the remap target itself,
        // not merely that the sort succeeds.
        assert_eq!(
            stage(&eff, "plan").needs,
            vec!["discover__knowledge_sync__knowledge_feature_update"],
            "{id}: stage 'plan' must depend on the real dev-discovery sink"
        );
    }
}

#[test]
fn it_effective_pipeline_revalidates() {
    let tpl = templates_dir();
    let pipe = pipeline::load(&tpl.join("dev-composed.yaml")).unwrap();
    let eff = expand(&pipe, &[tpl.as_path()]).unwrap();

    let dir = tmp_dir("revalidate");
    let out = dir.join("effective.yaml");
    std::fs::write(&out, serde_yaml::to_string(&eff).unwrap()).unwrap();
    // load() runs schema validation; must pass with namespaced names.
    pipeline::load(&out).expect("effective pipeline must re-validate against schema");
}

#[test]
fn it_cycle_is_detected() {
    let dir = tmp_dir("cycle");
    std::fs::write(
        dir.join("a.yaml"),
        "version: 4\nid: a\nstages:\n  - { name: s, type: pipeline, uses: b }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("b.yaml"),
        "version: 4\nid: b\nstages:\n  - { name: s, type: pipeline, uses: a }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("a.yaml")).unwrap();
    let err = expand(&pipe, &[dir.as_path()]).unwrap_err().to_string();
    assert!(err.contains("cycle"), "expected cycle error, got: {err}");
}

// WI-P3-2: the total flattened-stage count is bounded; a pipeline that
// exceeds its `settings.max_total_stages` bails, while the default (256)
// leaves normal pipelines untouched.
// WI-P0-4: a reused child's `{{ settings.X }}` binds to the CHILD's value,
// not the parent's, for its inlined stages.
#[test]
fn it_child_settings_bind_for_inlined_child() {
    let dir = tmp_dir("childsettings");
    std::fs::write(
        dir.join("child.yaml"),
        "version: 5\nid: childs\nsettings: { max_correction_iterations: 5 }\nstages:\n  - { name: work, agent: executor, inputs: { cap: \"{{ settings.max_correction_iterations }}\" } }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("parent.yaml"),
        "version: 5\nid: parents\nsettings: { max_correction_iterations: 2 }\nstages:\n  - { name: c, type: pipeline, uses: childs }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("parent.yaml")).unwrap();
    let eff = expand(&pipe, &[dir.as_path()]).unwrap();
    // The inlined child stage must see the CHILD's 5, not the parent's 2.
    assert_eq!(input_str(stage(&eff, "c__work"), "cap"), "5");
}

#[test]
fn it_total_stage_budget_enforced() {
    let dir = tmp_dir("stagebudget");
    std::fs::write(
        dir.join("wide.yaml"),
        "version: 5\nid: wide\nsettings: { max_total_stages: 2 }\nstages:\n  - { name: a, agent: analyzer }\n  - { name: b, agent: analyzer }\n  - { name: c, agent: analyzer }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("wide.yaml")).unwrap();
    let err = expand(&pipe, &[dir.as_path()]).unwrap_err().to_string();
    assert!(err.contains("exceeding the limit of 2"), "got: {err}");

    std::fs::write(
        dir.join("ok.yaml"),
        "version: 5\nid: okwide\nstages:\n  - { name: a, agent: analyzer }\n  - { name: b, agent: analyzer }\n  - { name: c, agent: analyzer }\n",
    )
    .unwrap();
    let pipe2 = pipeline::load(&dir.join("ok.yaml")).unwrap();
    assert!(
        expand(&pipe2, &[dir.as_path()]).is_ok(),
        "default limit must not reject a small pipeline"
    );
}

// WI-P2-7: a `type: loop` nested in a loop body is rejected at compose time.
#[test]
fn it_nested_loop_in_loop_body_rejected() {
    let dir = tmp_dir("nestloop");
    std::fs::write(
        dir.join("p.yaml"),
        "version: 5\nid: nest\nstages:\n  - name: outer\n    type: loop\n    body:\n      - name: inner\n        type: loop\n        body:\n          - { name: step, agent: executor }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("p.yaml")).unwrap();
    let err = expand(&pipe, &[dir.as_path()]).unwrap_err().to_string();
    assert!(err.contains("nested inside a loop body"), "got: {err}");
}

// WI-P2-7: a composite passing an input the child does not declare is rejected.
#[test]
fn it_unknown_child_input_rejected() {
    let dir = tmp_dir("unknowninput");
    std::fs::write(
        dir.join("child.yaml"),
        "version: 5\nid: ch\ninputs:\n  known: { kind: string }\nstages:\n  - { name: work, agent: executor, inputs: { x: \"{{ inputs.known }}\" } }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("parent.yaml"),
        "version: 5\nid: par\nstages:\n  - { name: c, type: pipeline, uses: ch, with: { known: \"a\", bogus: \"b\" } }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("parent.yaml")).unwrap();
    let err = expand(&pipe, &[dir.as_path()]).unwrap_err().to_string();
    assert!(
        err.contains("not declared by the referenced pipeline"),
        "got: {err}"
    );
}

// LOC-51: a composite's `when:` must reach its non-entry stages too — a
// skipped `needs` does not skip its successor, so without it the child's
// synthesis stage ran on a skipped review. A stage's own `when:` is kept.
#[test]
fn it_composite_when_reaches_non_entry_stages() {
    let dir = tmp_dir("compwhen");
    std::fs::write(
        dir.join("child.yaml"),
        "version: 5
id: chw
stages:
  - { name: axis, agent: reviewer }
  - { name: synth, agent: reviewer, needs: [axis], when: \"{{ inputs.x == 'y' }}\" }
  - { name: tail, agent: reviewer, needs: [synth] }
",
    )
    .unwrap();
    std::fs::write(
        dir.join("parent.yaml"),
        "version: 5
id: parw
inputs:
  track: { kind: string, default: standard }
  x: { kind: string, default: y }
stages:
  - { name: c, type: pipeline, uses: chw, when: \"{{ inputs.track == 'deep' }}\" }
  - { name: after, agent: executor, needs: [c] }
",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("parent.yaml")).unwrap();
    let eff = expand(&pipe, &[dir.as_path()]).unwrap();
    let cond = serde_yaml::Value::String("{{ inputs.track == 'deep' }}".into());
    for name in ["c__axis", "c__synth", "c__tail"] {
        assert_eq!(
            stage(&eff, name).composite_when,
            vec![cond.clone()],
            "{name}"
        );
    }
    assert!(stage(&eff, "c__synth").when.is_some());
    assert!(stage(&eff, "after").composite_when.is_empty());
}

// A dynamic fan-out's `from: {{ stages.<producer>.signals.<prop> }}` must be
// namespaced when the child pipeline is inlined, else the emitter can't
// resolve the producer stage.
#[test]
fn it_fanout_from_is_namespaced_on_inline() {
    let dir = tmp_dir("fanoutns");
    std::fs::write(
        dir.join("child.yaml"),
        "version: 5\nid: chfo\nstages:\n  - { name: plan, agent: planner }\n  - name: work\n    agent: executor\n    needs: [plan]\n    fan_out: { from: \"{{ stages.plan.signals.shards }}\", max: 4 }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("parent.yaml"),
        "version: 5\nid: parfo\nstages:\n  - { name: c, type: pipeline, uses: chfo }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("parent.yaml")).unwrap();
    let eff = expand(&pipe, &[dir.as_path()]).unwrap();
    let work = stage(&eff, "c__work");
    let from = work.fan_out.as_ref().unwrap().from.as_deref().unwrap();
    assert_eq!(from, "{{ stages.c__plan.signals.shards }}");
}

// A doubly-composite entry (an entry stage reached through two nested
// `uses:` levels) is stamped by the OUTERMOST composite only — one
// Workflow-pass boundary per top-level `uses:`, not one per nesting
// level. The inner stamp (`m`) must be overwritten by the outer one
// (`c`), never merged or left as a second, inner-scoped marker.
#[test]
fn it_nested_composite_entry_is_stamped_by_the_outermost_uses() {
    let dir = tmp_dir("nestedentry");
    std::fs::write(
        dir.join("inner.yaml"),
        "version: 5\nid: innerdbl\nstages:\n  - { name: x, agent: executor }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("mid.yaml"),
        "version: 5\nid: middbl\nstages:\n  - { name: m, type: pipeline, uses: innerdbl }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("parent.yaml"),
        "version: 5\nid: outerdbl\nstages:\n  - { name: c, type: pipeline, uses: middbl }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("parent.yaml")).unwrap();
    let eff = expand(&pipe, &[dir.as_path()]).unwrap();
    let entry = stage(&eff, "c__m__x");
    assert_eq!(
        entry.composite_entry.as_deref(),
        Some("c"),
        "the outermost composite (`c`) must own the pass boundary, not the inner `m`"
    );
}

// F-5: `merge_findings.from` names producer stages the "bare name" way
// (like `needs`, not a handlebars span), so it must be namespaced the
// same way `needs` already is on inline composition — mirror of
// `fanout_from_is_namespaced_on_inline` for the other encoding.
#[test]
fn it_merge_findings_from_is_namespaced_on_inline() {
    let dir = tmp_dir("mergefindns");
    std::fs::write(
        dir.join("child.yaml"),
        "version: 5\nid: chmf\nstages:\n  - { name: a, agent: reviewer, outputs: [findings.json] }\n  - { name: b, agent: reviewer, outputs: [findings.json] }\n  - name: synth\n    agent: reviewer\n    needs: [a, b]\n    merge_findings: { from: [a, b], out: findings.json }\n    outputs: [findings.json]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("parent.yaml"),
        "version: 5\nid: parmf\nstages:\n  - { name: c, type: pipeline, uses: chmf }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("parent.yaml")).unwrap();
    let eff = expand(&pipe, &[dir.as_path()]).unwrap();
    let synth = stage(&eff, "c__synth");
    let from = &synth.merge_findings.as_ref().unwrap().from;
    assert_eq!(from, &vec!["c__a".to_string(), "c__b".to_string()]);
}

#[test]
fn it_missing_reference_errors() {
    let dir = tmp_dir("missing");
    std::fs::write(
        dir.join("p.yaml"),
        "version: 4\nid: p\nstages:\n  - { name: s, type: pipeline, uses: nope }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("p.yaml")).unwrap();
    let err = expand(&pipe, &[dir.as_path()]).unwrap_err().to_string();
    assert!(err.contains("unknown pipeline reference"), "got: {err}");
}

#[test]
fn it_required_child_input_must_be_provided() {
    let dir = tmp_dir("reqinput");
    std::fs::write(
        dir.join("child.yaml"),
        "version: 4\nid: child\ninputs:\n  must: { required: true, kind: string }\nstages:\n  - { name: work, agent: executor, inputs: { x: \"{{ inputs.must }}\" } }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("parent.yaml"),
        "version: 4\nid: parent\nstages:\n  - { name: c, type: pipeline, uses: child }\n",
    )
    .unwrap();
    let pipe = pipeline::load(&dir.join("parent.yaml")).unwrap();
    let err = expand(&pipe, &[dir.as_path()]).unwrap_err().to_string();
    assert!(err.contains("required input 'must'"), "got: {err}");
}

// ======================================================================
// Lot T ratchet: one cargo test per migration rule, locking down the
// park's post-migration state so it cannot regress. Every test below
// PARSES the YAML (via `pipeline::load`, same as the production code
// path) and walks the resulting structure — never a raw line-oriented
// grep of the file text. That distinction is load-bearing: a raw count
// of the substring "model:" over these 39 templates finds 260 lines,
// but only 259 are real pins (the 260th is prose inside a
// `description:`), and 47 of the real pins live inside single-line
// inline flow mappings (`{ name: x, model: sonnet }`) that a
// line-oriented scan would misparse as one unit instead of two fields.
// Measured on ae20d7a / 2026-09-11 — verify these counts on the tree
// you are running against, do not force them.
// ======================================================================

/// Recursively collect every string scalar reachable from a `serde_yaml`
/// value (sequence/mapping contents), preserving nothing about its
/// position — callers only care about substring content.
fn collect_yaml_strings<'a>(v: &'a serde_yaml::Value, out: &mut Vec<&'a str>) {
    match v {
        serde_yaml::Value::String(s) => out.push(s.as_str()),
        serde_yaml::Value::Sequence(seq) => {
            for item in seq {
                collect_yaml_strings(item, out);
            }
        }
        serde_yaml::Value::Mapping(m) => {
            for val in m.values() {
                collect_yaml_strings(val, out);
            }
        }
        _ => {}
    }
}

/// Every string in `pipe` that could plausibly embed a `{{ inputs.X }}`
/// handlebars reference: pipeline/stage `description`/`policy`, a
/// stage's `inputs:`/`with:` call arguments, `when:`/`gate:`/
/// `max_iterations:`, its `scope:` path lists, and the fan-out /
/// plan-tasks merge hints. Deliberately excludes `Pipeline.inputs`
/// (`InputSpec.description` is schema documentation for a human filling
/// in `--inputs`, never evaluated as an expression). Recurses into loop
/// bodies via `pipeline::flat_stages`; a composite (`type: pipeline`)
/// stage's own referenced pipeline is a separate file, walked on its own
/// turn by the same loop in each caller.
fn all_template_strings(pipe: &Pipeline) -> Vec<&str> {
    let mut out = vec![pipe.description.as_str()];
    out.extend(pipe.policy.iter().map(String::as_str));
    for st in pipeline::flat_stages(pipe) {
        out.push(st.description.as_str());
        out.extend(st.policy.iter().map(String::as_str));
        for v in st.inputs.values() {
            collect_yaml_strings(v, &mut out);
        }
        for v in st.with.values() {
            collect_yaml_strings(v, &mut out);
        }
        if let Some(w) = &st.when {
            collect_yaml_strings(w, &mut out);
        }
        if let Some(g) = &st.gate {
            collect_yaml_strings(g, &mut out);
        }
        if let Some(mi) = &st.max_iterations {
            collect_yaml_strings(mi, &mut out);
        }
        if let Some(sc) = &st.scope {
            out.extend(sc.allowed.iter().map(String::as_str));
            out.extend(sc.denied.iter().map(String::as_str));
            out.extend(sc.writes.iter().map(String::as_str));
            out.extend(sc.reads.iter().map(String::as_str));
        }
        if let Some(fo) = &st.fan_out {
            out.extend(fo.items.iter().map(String::as_str));
            if let Some(f) = &fo.from {
                out.push(f.as_str());
            }
            if let Some(h) = &fo.merge_hint {
                out.push(h.as_str());
            }
        }
        if let Some(pt) = &st.plan_tasks {
            out.push(pt.from.as_str());
            if let Some(h) = &pt.merge_hint {
                out.push(h.as_str());
            }
        }
    }
    out
}

/// Every `inputs.<NAME>` identifier found strictly inside a `{{ ... }}`
/// handlebars span of `text` — never a bare `inputs.X` substring, which
/// can legitimately appear in prose (a description explaining "lands in
/// inputs.target" is not itself a reference the schema must satisfy).
/// The identifier is matched in full (`[A-Za-z0-9_]+`), so
/// `inputs.target_path` is never mistaken for a truncated `inputs.target`.
fn input_refs_in(text: &str) -> Vec<String> {
    use once_cell::sync::Lazy;
    static SPAN: Lazy<regex::Regex> = Lazy::new(|| regex::Regex::new(r"\{\{([^}]*)\}\}").unwrap());
    static NAME: Lazy<regex::Regex> =
        Lazy::new(|| regex::Regex::new(r"inputs\.([A-Za-z0-9_]+)").unwrap());
    let mut out = Vec::new();
    for span in SPAN.captures_iter(text) {
        for name in NAME.captures_iter(&span[1]) {
            out.push(name[1].to_string());
        }
    }
    out
}

// 1) R-*: the base sanity check every other test below depends on — every
// template in the park must still load, expand (composites inlined) and
// topo-sort. Catches a template that fails to even parse or compose (bad
// YAML, a broken `uses:`, a cycle, an unresolved `needs:`) that a
// narrower rule-specific test below would never touch. The fail-closed
// count guards against the whole test silently vacuously passing if
// `templates_dir()` ever pointed at an empty or missing directory.
#[test]
fn it_every_template_in_the_park_loads_and_expands() {
    let tpl = templates_dir();
    let roots = [tpl.as_path()];
    let discovered = pipeline::discover(&roots).expect("discover templates/");
    let n = discovered.len();
    assert!(
        n >= 39,
        "aucun template decouvert - la disposition du depot a change"
    );
    for (id, path) in discovered {
        let pipe =
            pipeline::load(&path).unwrap_or_else(|e| panic!("load {id} ({}): {e}", path.display()));
        let eff = expand(&pipe, &roots).unwrap_or_else(|e| panic!("expand {id}: {e}"));
        // The `KNOWN_TERMINAL_REMAP_REGRESSION` named-exception list that
        // stood here (7 templates asserted to FAIL `topo_sort`, because a
        // composite terminal that was itself composite got remapped to a
        // name that never survives expansion) is gone: the bug it tracked
        // is fixed. `composite_terminals` is now built from the flattened
        // `child_flat` rather than the raw `child.stages`, so there is no
        // exception left — every template must topo-sort. The dedicated
        // regression tests are, below in this module,
        // `nested_composite_terminal_remaps_downstream_needs_to_the_real_sink`
        // and `templates_composing_dev_discovery_topo_sort`, plus
        // `workflow_emit::nested_composite_sink_is_emitted_as_a_resolvable_upstream`
        // for the emitted `up(...)` call site.
        pipeline::topo_sort(&eff).unwrap_or_else(|e| panic!("topo_sort {id}: {e}"));
    }
}

// 3) R-KIND-1: a template marked `kind: fragment` is a composition brick,
// never meant to run standalone, so if nothing in the park actually
// `uses:` it, it is a dead file nobody discovers by browsing
// `templates/` (marking it `fragment` hides it from a human's mental map
// of runnable pipelines, but grants no benefit if truly orphaned). This
// is the test that would have caught the `dev-tests-csharp` orphan
// before Lot T archived it (T8) instead of leaving it to a human's
// periodic audit.
#[test]
fn it_every_fragment_is_referenced_by_some_uses() {
    let tpl = templates_dir();
    let roots = [tpl.as_path()];
    let discovered = pipeline::discover(&roots).expect("discover templates/");

    let mut fragments: Vec<String> = Vec::new();
    let mut used: HashSet<String> = HashSet::new();
    for (id, path) in &discovered {
        let pipe = pipeline::load(path).unwrap_or_else(|e| panic!("load {id}: {e}"));
        if pipe.kind == "fragment" {
            fragments.push(id.clone());
        }
        for st in pipeline::flat_stages(&pipe) {
            if let Some(u) = &st.uses {
                used.insert(u.clone());
                // `uses:` can also name a path (`dir/child.yaml`); a
                // fragment referenced that way still counts, matched on
                // the referencing file's basename.
                if let Some(stem) = Path::new(u).file_stem().and_then(|s| s.to_str()) {
                    used.insert(stem.to_string());
                }
            }
        }
    }

    for id in &fragments {
        assert!(
            used.contains(id),
            "template {id} is kind: fragment but no `uses:` anywhere in the park references it - orphaned fragment"
        );
    }
}

// 4) R-INP-1: a `{{ inputs.X }}` reference to an input the pipeline never
// declares in its own `inputs:` block silently resolves to nothing at
// render time (the literal `{{ inputs.X }}` text is left in the emitted
// prompt instead of failing) — this is the class of bug where an input
// gets renamed or removed but a stray reference to the old name survives
// in some other stage. `target` and `jira_key` are exempt by name: the
// CLI driver injects both unconditionally regardless of what a pipeline
// declares (see `pipeline::validate_inputs`'s own doc comment), so
// several templates read them without ever declaring them.
#[test]
fn it_every_input_reference_is_declared() {
    let tpl = templates_dir();
    let roots = [tpl.as_path()];
    for (id, path) in pipeline::discover(&roots).expect("discover templates/") {
        let pipe = pipeline::load(&path).unwrap_or_else(|e| panic!("load {id}: {e}"));
        for text in all_template_strings(&pipe) {
            for name in input_refs_in(text) {
                if name == "target" || name == "jira_key" {
                    continue;
                }
                assert!(
                    pipe.inputs.contains_key(&name),
                    "template {id}: `{{{{ inputs.{name} }}}}` is referenced but not declared in `inputs:` (found in {text:?})"
                );
            }
        }
    }
}

// 5) R-INP-2: `InputSpec::description` is a `String`, not an
// `Option<String>` — the type lets it silently default to `""`, so an
// empty description on a `required: true` input slips through schema
// validation and stays invisible until a human reads the rendered prompt
// and finds no explanation of what to actually pass. An optional input
// is exempt: it can reasonably lean on its `default:` to communicate
// intent instead.
#[test]
fn it_every_required_input_has_a_description() {
    let tpl = templates_dir();
    let roots = [tpl.as_path()];
    for (id, path) in pipeline::discover(&roots).expect("discover templates/") {
        let pipe = pipeline::load(&path).unwrap_or_else(|e| panic!("load {id}: {e}"));
        for (name, spec) in &pipe.inputs {
            if spec.required {
                assert!(
                    !spec.description.trim().is_empty(),
                    "template {id}: required input '{name}' has no description"
                );
            }
        }
    }
}

// 6) R-INP-3: a declared input nobody reads anywhere is either dead
// weight (safe to delete) or wired through a channel this scan cannot
// see — every survivor in today's park is the latter, so each gets a
// NAMED, commented exception here instead of a silent pass that could
// just as easily hide a real dead input tomorrow. `skills_by.input`
// counts as a reference even though it is not a `{{ inputs.X }}`
// handlebars span: `SkillsBy::resolve` reads that input's runtime value
// directly, exactly like a handlebars ref would — without this,
// `dev.yaml`'s `stack` input (read only via `skills_by: { input: stack,
// ... }`) would wrongly read as unreferenced and fail this test.
#[test]
fn it_every_declared_input_is_referenced() {
    // `feature` feeds `run::feature_key` (git branch name AND vault
    // folder) entirely outside prompt rendering, so it is never a
    // `{{ inputs.feature }}` handlebars span in these 21 templates
    // specifically. `gha-fix` / `sonar-fix` / `pr-comments` set it from
    // the CI autopilot's dispatch plan (the PR's ticket key) rather than
    // from a `{{ feature }}` on the command line, but the same rule
    // applies: nothing in their stage bodies renders it. `func-doc.yaml`
    // also declares `feature` but DOES reference `{{ inputs.feature }}`
    // directly (twice) — it is therefore correctly absent from this
    // list; adding it back here would hide a real regression if that
    // reference were ever deleted.
    const FEATURE_EXEMPT: &[&str] = &[
        "cartography-cheat",
        "correction-after-test-dev",
        "dev",
        "dev-aidp",
        "dev-aidp-viewer",
        "dev-angular",
        "dev-composed",
        "dev-csharp",
        "dev-csharp-cheat-stack",
        "dev-csharp-short",
        "dev-flow",
        "dev-from-audit",
        "dev-from-audit-lambda-ts",
        "dev-lambda-ts",
        "dev-lambda-tsgit",
        "dev-model-mix",
        "cheat-local-dev",
        "gha-fix",
        "knowledge-init",
        "pr-comments",
        "sonar-fix",
        "test-csharp",
    ];

    let tpl = templates_dir();
    let roots = [tpl.as_path()];
    for (id, path) in pipeline::discover(&roots).expect("discover templates/") {
        let pipe = pipeline::load(&path).unwrap_or_else(|e| panic!("load {id}: {e}"));

        let mut referenced: HashSet<String> = HashSet::new();
        for text in all_template_strings(&pipe) {
            referenced.extend(input_refs_in(text));
        }
        for st in pipeline::flat_stages(&pipe) {
            if let Some(sb) = &st.skills_by {
                referenced.insert(sb.input.clone());
            }
        }

        for name in pipe.inputs.keys() {
            if referenced.contains(name) {
                continue;
            }
            let exempt = (name == "feature" && FEATURE_EXEMPT.contains(&id.as_str()))
                // ticket_id: mapped by test-us-e2e.yaml's `with:` into its
                // composed `design` stage (`uses: test-scenarios`) — not
                // read inside test-scenarios.yaml itself, but
                // `compose::expand` fails hard on a child input the
                // parent maps that the child does not declare, so
                // removing it here breaks composition even though this
                // scan sees no reference.
                || (name == "ticket_id" && id == "test-scenarios")
                // pr: declared on these 3, but every stage in them reads
                // `inputs.target` instead — a documented detour (see
                // each file's own comment), not dead weight.
                || (name == "pr" && matches!(id.as_str(), "gha-fix" | "pr-comments" | "sonar-fix"))
                // prompt: cheat-local-dev declares it as an alternative to
                // jira_keys (documented at the top of the file), used by the
                // planner stage to frame the discovery, but not referenced in
                // any stage input binding or handlebars template.
                || (name == "prompt" && id == "cheat-local-dev");

            assert!(
                exempt,
                "template {id}: declared input '{name}' is never referenced (no handlebars span, no skills_by.input) and is not in a named exception list"
            );
        }
    }
}

// 7) R-POL-1: the ONE lexical/heuristic test in this ratchet — every
// other test here parses structure, but "imperative/prohibitive doctrine
// left in prose" has no structural shape to test for, so this greps on
// purpose. Doctrine belongs in `policy:` (rendered under its own "##
// Règles non négociables" heading by `prompt.rs`), never smuggled back
// into `description:`, where nothing stops a future edit from drifting
// it out of sync with the real rule. Scoped to `Pipeline.description`
// and `Stage.description` only (recursing into loop bodies) —
// `InputSpec.description` is schema documentation for a human filling in
// `--inputs`, a different audience, and scanning it would catch
// unrelated false positives (e.g. an enum input documenting its own
// `always`/`never` VALUES in prose).
#[test]
fn it_no_doctrine_left_in_descriptions() {
    // Restrict the markers to words that are genuinely prohibitive
    // ("never"/"jamais"/"must not") — NOT "always"/"toujours", which
    // mostly narrate a factual constant (e.g. dev-aidp.yaml: "DEMAND is
    // always plain text") and would drag in false positives beyond the
    // named list below. If a future rewrite trips a NEW false positive,
    // the fix is to narrow this regex further, never to widen the
    // exception list to paper over it.
    let markers = regex::Regex::new(
        r"(?i)\b(never|jamais|must\s+not|must\s+never|ne\s+doit\s+jamais|ne\s+fait\s+jamais)\b",
    )
    .unwrap();

    // Named, commented exceptions: known false positives where the
    // matched word describes a mechanism or an architecture boundary,
    // not anti-gaming doctrine directed at a correction loop.
    const EXEMPT: &[&str] = &[
        // "Ce pipeline N'ÉCRIT JAMAIS dans le dépôt du service" states
        // what this pipeline touches (read-only cartography), not a
        // correction-loop rule.
        "cartography-cheat",
        // "which this pipeline reads but never edits" states the
        // viewer/daemon architecture boundary, not doctrine.
        "dev-aidp-viewer",
        // "the unused one is never dispatched" describes the dual-mode
        // `when:` compile-time skip mechanism, not a rule for the model.
        "dev-discovery",
        // "must not both touch" / "never production code" describe the
        // two-stage split's file ownership, not anti-gaming doctrine.
        "dev-tests-csharp-split",
    ];

    let tpl = templates_dir();
    let roots = [tpl.as_path()];
    for (id, path) in pipeline::discover(&roots).expect("discover templates/") {
        if EXEMPT.contains(&id.as_str()) {
            continue;
        }
        let pipe = pipeline::load(&path).unwrap_or_else(|e| panic!("load {id}: {e}"));
        assert!(
            !markers.is_match(&pipe.description),
            "template {id}: pipeline description still carries doctrine-sounding prose - move it to `policy:` ({:?})",
            pipe.description
        );
        for st in pipeline::flat_stages(&pipe) {
            assert!(
                !markers.is_match(&st.description),
                "template {id}, stage {}: stage description still carries doctrine-sounding prose - move it to `policy:` ({:?})",
                st.name,
                st.description
            );
        }
    }
}

// 8) R-ID-1: `uses: <name>` and `--pipeline <id>` both resolve a bare
// name against either a filename or a discovered `id:` (see
// `compose::resolve_ref` and `pipeline::discover`) — when a file's `id:`
// disagrees with its own filename, `uses: <filename-without-extension>`
// silently loads whatever OTHER pipeline happens to declare that id,
// instead of failing loud. T8 fixed the one known mismatch
// (`devPlan.yaml` -> `dev-model-mix.yaml`); this pins it down so it
// cannot come back unnoticed.
#[test]
fn it_template_id_matches_its_filename() {
    let tpl = templates_dir();
    let roots = [tpl.as_path()];
    for (id, path) in pipeline::discover(&roots).expect("discover templates/") {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        assert_eq!(
            stem,
            id,
            "template at {}: id '{}' does not match its filename stem '{}'",
            path.display(),
            id,
            stem
        );
    }
}

// 9) A stray `.bak` / editor-swap file left in `templates/` by a bad
// merge or an interrupted edit sits invisible forever: `pipeline::
// discover` already filters to `.yaml`, so nothing else in the CLI path
// would ever surface it. `templates/legacy/README.md` is the one
// deliberate non-yaml file (see `pipeline::ARCHIVE_DIR`), covered by
// allowing `.md` everywhere rather than special-casing that directory.
#[test]
fn it_no_backup_files_in_templates() {
    let tpl = templates_dir();
    for entry in walkdir::WalkDir::new(&tpl)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let ext = entry.path().extension().and_then(|e| e.to_str());
        assert!(
            matches!(ext, Some("yaml") | Some("md")),
            "unexpected non-yaml/md file under templates/: {}",
            entry.path().display()
        );
    }
}

// 10) `rolling_context_window` was removed as a typed `Settings` field
// (see `pipeline::tests::removed_rolling_context_window_lands_in_extra_
// not_a_typed_field`), but `Settings` carries `#[serde(flatten)] extra`,
// so a template that still sets it — or misspells a real setting —
// deserializes fine and is silently swallowed forever, never surfacing
// as an error anywhere else. This is the only test that would ever
// catch that.
#[test]
fn it_no_template_sets_a_dead_setting() {
    let tpl = templates_dir();
    let roots = [tpl.as_path()];
    for (id, path) in pipeline::discover(&roots).expect("discover templates/") {
        let pipe = pipeline::load(&path).unwrap_or_else(|e| panic!("load {id}: {e}"));
        assert!(
            !pipe.settings.extra.contains_key("rolling_context_window"),
            "template {id} still sets the removed setting `rolling_context_window:` (silently swallowed by Settings::extra)"
        );
    }
}

// 11) R-DUP-1: the decisive proof of the dev.yaml/dev-lambda-ts.yaml
// consolidation — `implement`'s skill list now routes through
// `skills_by` keyed on `stack` instead of dev.yaml and dev-lambda-ts.yaml
// each hard-coding a near-duplicate list. Needs neither a compiled
// binary nor a fixture: `SkillsBy::resolve` must reproduce
// dev-lambda-ts.yaml's `implement.skills` EXACTLY (same content, same
// ORDER — `prompt.rs` renders one bullet per skill in list order, so a
// reordering is a different prompt). The day dev-lambda-ts.yaml's skill
// list diverges from what this resolves to, this test goes red — that IS
// the signal: either dev.yaml's `skills_by.map` is stale, or
// dev-lambda-ts.yaml earned a genuine difference and should stop being
// treated as a collapsed duplicate.
#[test]
fn it_collapsed_variants_reproduce_their_predecessor() {
    let tpl = templates_dir();
    let dev = pipeline::load(&tpl.join("dev.yaml")).unwrap();
    let dev_lambda_ts = pipeline::load(&tpl.join("dev-lambda-ts.yaml")).unwrap();

    let dev_implement = stage(&dev, "implement");
    let lambda_ts_implement = stage(&dev_lambda_ts, "implement");

    let skills_by = dev_implement
        .skills_by
        .as_ref()
        .expect("dev.yaml's implement stage must declare skills_by");

    let resolved_lambda_ts = skills_by.resolve(&dev_implement.skills, Some("lambda-ts"));
    assert_eq!(
        resolved_lambda_ts, lambda_ts_implement.skills,
        "dev.yaml's skills_by.resolve(_, \"lambda-ts\") must reproduce dev-lambda-ts.yaml's implement.skills exactly"
    );

    // `None` and the unmapped-but-named "generic" both fall back to the
    // SAME generic bucket — the multi-stack list dev.yaml hard-coded
    // before Lot T.
    let expected_generic = vec![
        "graphify-context".to_string(),
        "csharp-dev-aidp".to_string(),
        "lambda-ts-dev-aidp".to_string(),
        "feature-testing-aidp".to_string(),
        "reqnroll-testing-aidp".to_string(),
    ];
    assert_eq!(
        skills_by.resolve(&dev_implement.skills, Some("generic")),
        expected_generic
    );
    assert_eq!(
        skills_by.resolve(&dev_implement.skills, None),
        expected_generic
    );
}

#[test]
fn an_unknown_reference_is_a_typed_error() {
    let error = resolve_ref("no-such-pipeline", &[]).unwrap_err();
    assert!(matches!(
        error.downcast_ref::<ComposeError>(),
        Some(ComposeError::Invalid(_))
    ));
}
