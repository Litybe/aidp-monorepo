use super::*;

fn composed(parent: &str, child: &str) -> anyhow::Result<Pipeline> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("child.yaml"), child).unwrap();
    let pipe = pipeline::parse(parent).unwrap();
    expand(&pipe, &[dir.path()])
}

fn stage<'a>(pipe: &'a Pipeline, name: &str) -> &'a Stage {
    pipe.stages.iter().find(|s| s.name == name).unwrap()
}

fn text(value: &Option<serde_yaml::Value>) -> &str {
    value.as_ref().and_then(|v| v.as_str()).unwrap()
}

#[test]
fn a_compound_expression_has_each_of_its_references_rewritten() {
    let child = r#"
version: 5
id: child
inputs:
  track: { kind: string }
  publish: { kind: bool }
  mode: { kind: string, default: fast }
stages:
  - { name: scan, agent: analyzer, outputs: [report.json] }
  - { name: member, agent: analyzer, needs: [scan], when: "{{ inputs.track in ['standard','deep'] }}" }
  - { name: negated, agent: analyzer, needs: [scan], when: "{{ not inputs.publish | default(false) }}" }
  - { name: fallback, agent: analyzer, needs: [scan], when: "{{ inputs.mode == 'inputs.mode' }}" }
  - { name: chained, agent: analyzer, needs: [scan], when: "{{ stages.scan.outputs.report.ok == true }}" }
"#;
    let parent = r#"
version: 5
id: parent
inputs:
  size: { kind: string }
stages:
  - name: c
    type: pipeline
    uses: child
    with: { track: "{{ inputs.size }}", publish: true }
    outputs: [{ name: summary, from: scan.report }]
  - { name: after, agent: analyzer, needs: [c], when: "{{ stages.c.outputs.summary.ok != false }}" }
"#;
    let eff = composed(parent, child).unwrap();
    assert_eq!(
        text(&stage(&eff, "c__member").when),
        "{{ inputs.size in ['standard','deep'] }}"
    );
    assert_eq!(
        text(&stage(&eff, "c__negated").when),
        "{{ not true | default(false) }}"
    );
    assert_eq!(
        text(&stage(&eff, "c__fallback").when),
        "{{ 'fast' == 'inputs.mode' }}"
    );
    assert_eq!(
        text(&stage(&eff, "c__chained").when),
        "{{ stages.c__scan.outputs.report.ok == true }}"
    );
    assert_eq!(
        text(&stage(&eff, "after").when),
        "{{ stages.c__scan.outputs.report.ok != false }}"
    );
}

#[test]
fn a_child_skills_by_reads_the_value_the_composite_binds() {
    let child = r#"
version: 5
id: child
inputs:
  stack: { kind: string }
stages:
  - name: build
    agent: executor
    skills: [base]
    skills_by: { input: stack, map: { rust: [cargo] }, default: [generic] }
"#;
    let parent = r#"
version: 5
id: parent
inputs:
  lang: { kind: string }
stages:
  - { name: renamed, type: pipeline, uses: child, with: { stack: "{{ inputs.lang }}" } }
  - { name: literal, type: pipeline, uses: child, with: { stack: rust } }
"#;
    let eff = composed(parent, child).unwrap();
    let renamed = stage(&eff, "renamed__build");
    assert_eq!(renamed.skills_by.as_ref().unwrap().input, "lang");
    let literal = stage(&eff, "literal__build");
    assert!(literal.skills_by.is_none());
    assert_eq!(literal.skills, ["base", "cargo"]);
}

#[test]
fn an_unbound_child_input_never_reads_the_parent_input_of_the_same_name() {
    let child = r#"
version: 5
id: child
inputs:
  k: { kind: string }
stages:
  - { name: bare, agent: executor, inputs: { v: "{{ inputs.k }}" }, when: "{{ inputs.k }}" }
  - { name: compound, agent: executor, when: "{{ inputs.k | default('x') == 'x' }}" }
"#;
    let parent = r#"
version: 5
id: parent
inputs:
  k: { kind: string }
stages:
  - { name: c, type: pipeline, uses: child }
"#;
    let eff = composed(parent, child).unwrap();
    let bare = stage(&eff, "c__bare");
    assert_eq!(bare.inputs.get("v").and_then(|v| v.as_str()), Some(""));
    assert_eq!(text(&bare.when), "false");
    assert_eq!(
        text(&stage(&eff, "c__compound").when),
        "{{ null | default('x') == 'x' }}"
    );
}

#[test]
fn a_child_loop_without_a_ceiling_keeps_the_child_setting() {
    let child = r#"
version: 5
id: child
settings: { max_correction_iterations: 5 }
stages:
  - name: fix
    type: loop
    body:
      - { name: step, agent: executor }
"#;
    let parent = r#"
version: 5
id: parent
settings: { max_correction_iterations: 2 }
stages:
  - { name: c, type: pipeline, uses: child }
"#;
    let eff = composed(parent, child).unwrap();
    assert_eq!(
        stage(&eff, "c__fix").max_iterations,
        Some(serde_yaml::Value::from(5))
    );
}

fn nested_child(dir: &Path) {
    std::fs::write(
        dir.join("grand.yaml"),
        "version: 5\nid: grand\nstages:\n  - { name: scan, agent: analyzer, outputs: [report.json] }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("child.yaml"),
        "version: 5\nid: child\nstages:\n  - { name: x, type: pipeline, uses: grand, outputs: [{ name: report, from: scan.report }] }\n",
    )
    .unwrap();
}

#[test]
fn an_output_alias_resolves_through_a_nested_composite() {
    let dir = tempfile::tempdir().unwrap();
    nested_child(dir.path());
    let parent = r#"
version: 5
id: parent
stages:
  - { name: c, type: pipeline, uses: child, outputs: [{ name: summary, from: x.report }] }
  - { name: after, agent: analyzer, needs: [c], when: "{{ stages.c.outputs.summary.ok }}" }
  - { name: merged, agent: analyzer, needs: [c], merge_findings: { from: [c], out: findings.json } }
"#;
    let eff = expand(&pipeline::parse(parent).unwrap(), &[dir.path()]).unwrap();
    assert_eq!(
        text(&stage(&eff, "after").when),
        "{{ stages.c__x__scan.outputs.report.ok }}"
    );
    let merge = stage(&eff, "merged").merge_findings.as_ref().unwrap();
    assert_eq!(merge.from, ["c__x__scan"]);
}

#[test]
fn an_output_no_inner_stage_declares_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    nested_child(dir.path());
    let parent =
        "version: 5\nid: parent\nstages:\n  - { name: c, type: pipeline, uses: child, outputs: [missing] }\n";
    let err = expand(&pipeline::parse(parent).unwrap(), &[dir.path()]).unwrap_err();
    assert!(err.to_string().contains("output 'missing'"), "{err}");
}
