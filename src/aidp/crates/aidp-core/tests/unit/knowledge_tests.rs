use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

const TODAY: &str = "2026-03-01";
const BY: &str = "nouvelle-note";

fn base(name: &str, notes: &[(&str, &str)]) -> TempWorkspace {
    let workspace = TempWorkspace::new(&format!("knowledge-regression-{name}"));
    let dir = features_dir(workspace.path());
    std::fs::create_dir_all(&dir).unwrap();
    for (file, content) in notes {
        std::fs::write(dir.join(file), content).unwrap();
    }
    workspace
}

fn resolve_one(workspace: &TempWorkspace, query: &str) -> Resolution {
    resolve(workspace.path(), &[query.to_string()])
}

#[test]
fn a_reason_starting_with_a_yaml_indicator_keeps_the_frontmatter_readable() {
    let text = "---\nslug: ancienne\n---\n\n# Ancienne\n";
    let rewritten = supersede_frontmatter(text, BY, Some("[obsolete] remplacé"), TODAY);
    let fm = frontmatter(&rewritten);
    assert_eq!(fm_str(&fm, "slug").as_deref(), Some("ancienne"));
    assert_eq!(
        fm_str(&fm, "supersede_reason").as_deref(),
        Some("[obsolete] remplacé")
    );
}

#[test]
fn a_crlf_note_stays_crlf() {
    let text = "---\r\nslug: ancienne\r\n---\r\n\r\n# Ancienne\r\n";
    assert_eq!(
        supersede_frontmatter(text, BY, None, TODAY),
        "---\r\nslug: ancienne\r\nstatus: deprecated\r\nvalid_until: 2026-03-01\r\nsuperseded_by: nouvelle-note\r\n---\r\n\r\n# Ancienne\r\n"
    );
}

#[test]
fn superseding_a_retired_note_without_successor_never_targets_its_own_file() {
    let kb = base(
        "retired",
        &[(
            "limite-depot.md",
            "---\nstatus: deprecated\n---\n\n# Limite depot\n",
        )],
    );
    let resolution = resolve_one(&kb, "limite depot");
    assert_eq!(resolution.decision, Decision::Supersede);
    assert_eq!(resolution.slug.as_deref(), Some("limite-depot-v2"));
}

#[test]
fn creating_never_targets_an_existing_file_of_another_slug() {
    let kb = base(
        "create",
        &[(
            "plafond-retrait.md",
            "---\nslug: autre-chose\nfeature: Bonus de bienvenue\n---\n",
        )],
    );
    let resolution = resolve_one(&kb, "plafond retrait");
    assert_eq!(resolution.decision, Decision::Create);
    assert_eq!(resolution.slug.as_deref(), Some("plafond-retrait-v2"));
}

const RETIRED: &str = "---\nfeature: Limite depot\nstatus: deprecated\n---\n";

fn replaced_by(name: &str, successor: &str) -> String {
    format!("---\nfeature: {name}\nsuperseded_by: {successor}\n---\n")
}

#[test]
fn at_equal_score_the_active_note_wins_over_a_retired_one() {
    let kb = base(
        "tie",
        &[
            ("a-ancienne.md", RETIRED),
            ("b-active.md", "---\nfeature: Limite depot\n---\n"),
        ],
    );
    let resolution = resolve_one(&kb, "Limite depot");
    assert_eq!(resolution.decision, Decision::Update);
    assert_eq!(resolution.slug.as_deref(), Some("b-active"));
}

#[test]
fn the_superseded_by_chain_is_followed_to_the_current_note() {
    let kb = base(
        "chain",
        &[
            ("v1.md", &replaced_by("Limite depot", "v2")),
            ("v2.md", &replaced_by("Plafond", "v3")),
            ("v3.md", "---\nfeature: Encadrement\n---\n"),
        ],
    );
    let resolution = resolve_one(&kb, "Limite depot");
    assert_eq!(resolution.decision, Decision::Supersede);
    assert_eq!(resolution.slug.as_deref(), Some("v3"));
}

#[test]
fn a_note_superseded_by_itself_is_ambiguous() {
    let kb = base("cycle", &[("v1.md", &replaced_by("Limite depot", "v1"))]);
    let resolution = resolve_one(&kb, "Limite depot");
    assert_eq!(resolution.decision, Decision::Ambiguous);
    assert_eq!(resolution.target, None);
}

#[test]
fn the_superseded_note_is_named_even_when_its_successor_ranks_first() {
    let kb = base(
        "named",
        &[
            ("ancienne.md", &replaced_by("Limite depot", "nouvelle")),
            ("nouvelle.md", "---\nfeature: Limite depot mensuelle\n---\n"),
        ],
    );
    let resolution = resolve_one(&kb, "Limite depot");
    assert_eq!(resolution.candidates[0].slug, "nouvelle");
    let superseded = resolution.superseded.expect("superseded note");
    assert_eq!(superseded.slug, "ancienne");
}
