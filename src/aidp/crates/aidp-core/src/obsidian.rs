//! Knowledge note generation.
//!
//! The vault keeps knowledge and the documents a run produces; run state lives in the state
//! database. The only generated notes left are the navigation notes of the `Knowledge/` tree:
//! `Knowledge/_Knowledge.md`, `Knowledge/<repo>/_<repo>.md` and `Knowledge/<repo>/Features/_Features.md`.
//! They are written when knowledge changes ([`refresh_project_knowledge`], `aidp knowledge index`),
//! never when run state is saved, and read nothing but the `Knowledge/` tree.

use crate::clock::{Clock, SystemClock};
use crate::models::constants::obsidian::{
    FM_AIDP, FM_FEATURES, FM_PROJECTS, FM_REPO, FM_TAGS, FM_TOPICS, FM_UPDATED,
    NOTE_KIND_KNOWLEDGE, NOTE_KIND_KNOWLEDGE_FEATURES, NOTE_KIND_KNOWLEDGE_INDEX,
    TAG_KNOWLEDGE_INDEX,
};
use crate::vault;
use std::path::{Path, PathBuf};

/// Log one warning for a failed note write; a success prints nothing.
fn report_write_failure(outcome: Result<(), String>) {
    if let Err(error) = outcome {
        tracing::warn!(%error, "failed to write obsidian note");
    }
}

/// Writes the project, feature and index notes of one knowledge base: called when a stage
/// recorded knowledge or a run ended. A no-op when `knowledge_dir` is not a directory.
pub fn refresh_project_knowledge(vault_root: &Path, knowledge_dir: &Path, repo: &str) {
    if !knowledge_dir.is_dir() {
        return;
    }
    report_write_failure(write_knowledge_features_note(
        vault_root,
        knowledge_dir,
        repo,
        &SystemClock,
    ));
    report_write_failure(write_knowledge_project_note(
        vault_root,
        knowledge_dir,
        repo,
        &SystemClock,
    ));
    report_write_failure(write_knowledge_index(vault_root, &SystemClock));
}

/// [`refresh_project_knowledge`] for the knowledge base of `state`; a no-op for a legacy run.
/// Called once when a run ends, never on a state save.
pub fn refresh_knowledge_of_run(state: &crate::run::RunState) {
    if let (Some(vault_root), Some(dir), Some(repo)) =
        (&state.vault_root, &state.knowledge_root, &state.repo)
    {
        refresh_project_knowledge(vault_root, dir, repo);
    }
}

/// Write the knowledge index on its own — used by `aidp vault init` (a fresh vault has no
/// knowledge yet).
pub fn ensure_knowledge_index(vault_root: &Path) {
    let _ = std::fs::create_dir_all(vault_root.join(vault::PIPELINES_DIR));
    let _ = std::fs::create_dir_all(vault_root.join(vault::KNOWLEDGE_DIR));
    report_write_failure(write_knowledge_index(vault_root, &SystemClock));
}

/// Regenerate the knowledge-base index notes for every documented project, with
/// no run in hand — used by `aidp knowledge index`.
///
/// Needed on its own because the feature layer is edited by hand as much as it is
/// written by pipelines: adding a feature note in Obsidian must be enough to see
/// it in the index, without waiting for the next run to call [`refresh`].
/// Returns the number of projects reindexed.
pub fn refresh_knowledge(vault_root: &Path) -> usize {
    let root = vault_root.join(vault::KNOWLEDGE_DIR);
    let mut n = 0;
    for dir in child_dirs(&root) {
        let Some(repo) = dir.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        report_write_failure(write_knowledge_features_note(
            vault_root,
            &dir,
            repo,
            &SystemClock,
        ));
        report_write_failure(write_knowledge_project_note(
            vault_root,
            &dir,
            repo,
            &SystemClock,
        ));
        n += 1;
    }
    report_write_failure(write_knowledge_index(vault_root, &SystemClock));
    n
}

// ---------------------------------------------------------------------------
// Knowledge base notes (`Knowledge/`, a sibling of `Pipelines/`)
// ---------------------------------------------------------------------------

/// `Knowledge/<repo>/_<repo>.md` — the entry point into a project's durable
/// documentation. Lists each topic (one folder per knowledge stage) and the
/// notes it holds, so the base is navigable without knowing which run wrote what.
fn write_knowledge_project_note(
    vault_root: &Path,
    dir: &Path,
    repo: &str,
    clock: &dyn Clock,
) -> Result<(), String> {
    let path = vault::index_note(dir);
    let features = crate::knowledge::list(dir);
    let features_dir = crate::knowledge::features_dir(dir);
    // `Features/` has its own index note; listing it again under "Sujets" would
    // read as a second, different thing.
    let topics: Vec<PathBuf> = child_dirs(dir)
        .into_iter()
        .filter(|d| *d != features_dir)
        .collect();

    let fm: Vec<(&str, String)> = vec![
        (FM_AIDP, NOTE_KIND_KNOWLEDGE.into()),
        (FM_REPO, yaml_str(repo)),
        (FM_FEATURES, features.len().to_string()),
        (FM_TOPICS, topics.len().to_string()),
        (FM_UPDATED, yaml_str(&now_datetime(clock))),
        (
            "tags",
            yaml_list(&[
                "aidp/knowledge".to_string(),
                format!("aidp/repo/{}", tag_safe(repo)),
            ]),
        ),
    ];

    let mut b = String::new();
    b.push_str(&frontmatter(&fm));
    b.push_str(&format!("# {repo} — connaissance projet\n\n"));
    b.push_str("Documentation durable du service : ce qui reste vrai d'un ticket à l'autre. Les pipelines écrivent ici depuis leurs stages `knowledge:`, et **relisent** ce dossier avant toute recherche ou planification.\n\n");
    b.push_str("Deux couches : les **notes transverses** ci-dessous (ce que le service *est*) et une **note par feature métier** dans `Features/` — comment une capacité métier donnée fonctionne réellement : règles, flux, fichiers, cas limites. Un agent qui implémente un ticket lit la note de sa feature ; un agent qui découvre le service lit les notes transverses.\n\n");
    b.push_str("> [!tip] Éditable à la main\n> Corriger ou compléter une note ici bénéficie à tous les runs suivants : rien ne l'écrase, les stages mettent à jour en place.\n\n");

    let root_files = artifact_files(dir);
    if !root_files.is_empty() {
        b.push_str("## Notes transverses\n\n");
        for f in &root_files {
            b.push_str(&format!(
                "- {}\n",
                link_or_text(vault_root, f, &file_label(f))
            ));
        }
        b.push('\n');
    }

    b.push_str("## Features métier\n\n");
    if features.is_empty() {
        b.push_str("_Aucune feature documentée — le prochain run de dev en créera une._\n\n");
    } else {
        b.push_str(&format!(
            "Index complet : {}\n\n",
            link_or_text(vault_root, &vault::index_note(&features_dir), "Features")
        ));
        b.push_str("| Feature | Statut | Tickets |\n|---|---|---|\n");
        for f in &features {
            b.push_str(&format!(
                "| {} | {} | {} |\n",
                link_or_text(vault_root, &f.path, &inline(&f.name)),
                inline(&f.status),
                if f.tickets.is_empty() {
                    "—".to_string()
                } else {
                    inline(&f.tickets.join(", "))
                },
            ));
        }
        b.push('\n');
    }

    // "Sujets" only exists when something was actually filed under a subfolder:
    // an empty section headed "Sujets" reads as a missing feature of the base
    // rather than as the absence of subfolders, which is the normal state.
    if !topics.is_empty() {
        b.push_str("## Autres sujets\n\n");
        for t in &topics {
            b.push_str(&format!(
                "### {}\n\n",
                link_or_text(vault_root, &vault::index_note(t), &file_label(t))
            ));
            let files = artifact_files(t);
            if files.is_empty() {
                b.push_str("_(vide)_\n\n");
                continue;
            }
            for f in files {
                b.push_str(&format!(
                    "- {}\n",
                    link_or_text(vault_root, &f, &file_label(&f))
                ));
            }
            b.push('\n');
        }
    } else if root_files.is_empty() && features.is_empty() {
        b.push_str("_Base vide — lancer `knowledge-init` sur ce service pour l'amorcer._\n\n");
    }

    b.push_str(&format!(
        "Runs de ce repo : {}\n\n",
        link_or_text(
            vault_root,
            &vault::index_note(&vault_root.join(vault::PIPELINES_DIR).join(repo)),
            repo
        )
    ));
    b.push_str(&generated_footer());
    write_if_changed(&path, &b).map(|_| ())
}

/// `Knowledge/<repo>/Features/_Features.md` — the index of the per-feature layer.
///
/// Two tables, built from each note's own frontmatter so they stay a
/// by-product of the notes rather than a second thing to maintain: **Features
/// actives** (what `resolve` can update) and, only when non-empty,
/// **Historique — supersédées** (kept visible, never a target — see
/// [`crate::knowledge::FeatureNote::is_superseded`]), whose extra "Remplacée
/// par" column links to `superseded_by`'s target when it resolves in this
/// base. Skipped entirely when the layer is empty: an index note for an empty
/// folder is noise, and the project note already says the layer has nothing
/// in it.
fn write_knowledge_features_note(
    vault_root: &Path,
    dir: &Path,
    repo: &str,
    clock: &dyn Clock,
) -> Result<(), String> {
    let features_dir = crate::knowledge::features_dir(dir);
    let features = crate::knowledge::list(dir);
    if features.is_empty() {
        return Ok(());
    }
    let path = vault::index_note(&features_dir);

    let fm: Vec<(&str, String)> = vec![
        (FM_AIDP, NOTE_KIND_KNOWLEDGE_FEATURES.into()),
        (FM_REPO, yaml_str(repo)),
        (FM_FEATURES, features.len().to_string()),
        (FM_UPDATED, yaml_str(&now_datetime(clock))),
        (
            "tags",
            yaml_list(&[
                "aidp/knowledge-features".to_string(),
                format!("aidp/repo/{}", tag_safe(repo)),
            ]),
        ),
    ];

    let mut b = String::new();
    b.push_str(&frontmatter(&fm));
    b.push_str(&format!("# {repo} — features métier\n\n"));
    b.push_str("Une note par **feature métier** : ce que la feature fait, ses règles, son flux, les fichiers qui la portent, ses cas limites. C'est la granularité qu'un agent lit avant d'implémenter un ticket — les notes transverses du dossier parent disent ce que le service *est*, celles-ci disent comment une capacité métier *fonctionne*.\n\n");
    b.push_str("> [!info] Comment ces notes sont maintenues\n> À chaque run de dev, `aidp knowledge resolve` décide si le travail porte sur une feature déjà documentée (la note est mise à jour en place) ou sur une nouvelle (une note est créée). Les `aliases:` et `tickets:` du frontmatter sont ce qui rend cette décision fiable : les compléter à la main évite les doublons.\n\n");

    // Split active from superseded: a superseded note stays in the base (it
    // is the trace of how the feature used to work — see
    // `crate::knowledge::Decision::Supersede`), but listing it beside the
    // notes an agent should actually update would make it look like a live
    // target. The active table lists only what `resolve` can still update.
    let active: Vec<&crate::knowledge::FeatureNote> =
        features.iter().filter(|f| !f.is_superseded()).collect();
    let history: Vec<&crate::knowledge::FeatureNote> =
        features.iter().filter(|f| f.is_superseded()).collect();

    b.push_str("## Features actives\n\n");
    if active.is_empty() {
        b.push_str(
            "_Aucune feature active — tout est supersédé, voir l'historique ci-dessous._\n\n",
        );
    } else {
        b.push_str("| Feature | Statut | Domaine | Tickets | MAJ |\n|---|---|---|---|---|\n");
        for f in &active {
            b.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                link_or_text(vault_root, &f.path, &inline(&f.name)),
                inline(&f.status),
                f.area.as_deref().map(inline).unwrap_or_else(|| "—".into()),
                if f.tickets.is_empty() {
                    "—".to_string()
                } else {
                    inline(&f.tickets.join(", "))
                },
                f.updated
                    .as_deref()
                    .map(inline)
                    .unwrap_or_else(|| "—".into()),
            ));
        }
        b.push('\n');
    }

    if !history.is_empty() {
        b.push_str("## Historique — supersédées\n\n");
        b.push_str("Ces notes restent en place et lisibles à dessein : elles tracent comment la feature fonctionnait avant, ce qu'un agent doit connaître pour ne pas réintroduire l'ancien design. `resolve` ne les propose plus jamais comme cible de mise à jour.\n\n");
        b.push_str("| Feature | Statut | Domaine | Tickets | MAJ | Remplacée par |\n|---|---|---|---|---|---|\n");
        let mut by_slug_index: std::collections::HashMap<&str, &crate::knowledge::FeatureNote> =
            std::collections::HashMap::new();
        for n in &features {
            by_slug_index.entry(n.slug.as_str()).or_insert(n);
        }
        for f in &history {
            let replacement = match &f.superseded_by {
                Some(by) => {
                    let by_slug = crate::knowledge::slugify(by);
                    match by_slug_index.get(by_slug.as_str()) {
                        Some(target) => {
                            link_or_text(vault_root, &target.path, &inline(&target.name))
                        }
                        None => format!("`{}` (introuvable)", inline(by)),
                    }
                }
                None => "—".to_string(),
            };
            b.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                link_or_text(vault_root, &f.path, &inline(&f.name)),
                inline(&f.status),
                f.area.as_deref().map(inline).unwrap_or_else(|| "—".into()),
                if f.tickets.is_empty() {
                    "—".to_string()
                } else {
                    inline(&f.tickets.join(", "))
                },
                f.updated
                    .as_deref()
                    .map(inline)
                    .unwrap_or_else(|| "—".into()),
                replacement,
            ));
        }
        b.push('\n');
    }

    let with_aliases: Vec<&crate::knowledge::FeatureNote> =
        features.iter().filter(|f| !f.aliases.is_empty()).collect();
    if !with_aliases.is_empty() {
        b.push_str("## Autres noms\n\n");
        for f in with_aliases {
            b.push_str(&format!(
                "- **{}** — {}\n",
                inline(&f.name),
                inline(&f.aliases.join(", "))
            ));
        }
        b.push('\n');
    }

    b.push_str(&format!(
        "Connaissance transverse du service : {}\n\n",
        link_or_text(vault_root, &vault::index_note(dir), repo)
    ));
    b.push_str(&generated_footer());
    write_if_changed(&path, &b).map(|_| ())
}

/// `Knowledge/_Knowledge.md` — index of every documented project.
fn write_knowledge_index(vault_root: &Path, clock: &dyn Clock) -> Result<(), String> {
    let root = vault_root.join(vault::KNOWLEDGE_DIR);
    let path = vault::index_note(&root);
    let projects = child_dirs(&root);

    let fm: Vec<(&str, String)> = vec![
        (FM_AIDP, NOTE_KIND_KNOWLEDGE_INDEX.into()),
        (FM_PROJECTS, projects.len().to_string()),
        (FM_UPDATED, yaml_str(&now_datetime(clock))),
        (FM_TAGS, yaml_list(&[TAG_KNOWLEDGE_INDEX.to_string()])),
    ];

    let mut b = String::new();
    b.push_str(&frontmatter(&fm));
    b.push_str("# Connaissance projet\n\n");
    b.push_str("Un dossier par projet, indépendant des runs de pipeline. C'est la source de contexte que les pipelines lisent en premier.\n\n");
    if projects.is_empty() {
        b.push_str("_Aucun projet documenté._\n\n");
    } else {
        b.push_str("| Projet | Features | Sujets |\n|---|---|---|\n");
        for p in &projects {
            b.push_str(&format!(
                "| {} | {} | {} |\n",
                link_or_text(vault_root, &vault::index_note(p), &file_label(p)),
                crate::knowledge::list(p).len(),
                child_dirs(p).len()
            ));
        }
        b.push('\n');
    }
    b.push_str(&generated_footer());
    write_if_changed(&path, &b).map(|_| ())
}

/// Files directly inside `dir`, sorted, excluding generated index notes and the
/// stage prompt — i.e. what an agent actually produced.
fn artifact_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .map(|n| {
                    !n.starts_with(vault::NOTE_PREFIX) && !n.starts_with('.') && n != "prompt.md"
                })
                .unwrap_or(false)
        })
        .collect();
    out.sort();
    out
}

/// Immediate sub-directories, sorted, excluding Obsidian's own folders.
fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| e.file_name().to_str().is_some_and(|n| !n.starts_with('.')))
        .map(|e| e.path())
        .collect();
    v.sort();
    v
}

fn frontmatter(pairs: &[(&str, String)]) -> String {
    let mut s = String::from("---\n");
    for (k, v) in pairs {
        s.push_str(&format!("{k}: {v}\n"));
    }
    s.push_str("---\n\n");
    s
}

fn generated_footer() -> String {
    "\n---\n*Note générée par `aidp` — toute édition manuelle sera écrasée au prochain run.*\n"
        .to_string()
}

/// Quote a scalar only when YAML would otherwise mis-read it.
pub(crate) fn yaml_str(s: &str) -> String {
    let needs_quotes = s.is_empty()
        || s.trim() != s
        || s.contains(char::is_control)
        || s.chars()
            .next()
            .map(|c| !c.is_ascii_alphanumeric())
            .unwrap_or(true)
        || s.contains(|c: char| {
            matches!(
                c,
                ':' | '#'
                    | '{'
                    | '}'
                    | '['
                    | ']'
                    | ','
                    | '&'
                    | '*'
                    | '!'
                    | '|'
                    | '>'
                    | '\''
                    | '"'
                    | '%'
                    | '@'
                    | '`'
            )
        })
        || matches!(
            s.to_ascii_lowercase().as_str(),
            "true" | "false" | "null" | "yes" | "no" | "on" | "off"
        );
    if needs_quotes {
        serde_json::Value::String(s.to_string()).to_string()
    } else {
        s.to_string()
    }
}

fn yaml_list(items: &[String]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|i| yaml_str(i))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Obsidian tags allow letters, digits, `_`, `-`, `/`. Anything else breaks the
/// tag silently, so it becomes `-`.
fn tag_safe(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '/') {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// A vault-absolute wikilink when the target is inside the vault, otherwise the
/// raw path in code ticks — outputs may legitimately point at repo files or,
/// for `pr_url`-style outputs, at an external ID.
fn link_or_text(vault_root: &Path, target: &Path, alias: &str) -> String {
    match vault::rel_to(vault_root, target) {
        Some(rel) => {
            let rel = rel.strip_suffix(".md").unwrap_or(&rel).to_string();
            format!("[[{rel}|{alias}]]")
        }
        None => format!("`{}`", target.display()),
    }
}

fn file_label(p: &Path) -> String {
    p.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("?")
        .to_string()
}

/// Flatten to one line: a summary or follow-up dropped verbatim into a table
/// cell or list item would otherwise break the markdown around it.
fn inline(s: &str) -> String {
    s.replace(['\n', '\r'], " ")
        .replace('|', "\\|")
        .trim()
        .to_string()
}

fn now_datetime(clock: &dyn Clock) -> String {
    clock.now_utc().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Write only on a real change: `refresh` runs on every `aidp` call touching the
/// run, and rewriting identical bytes would make Obsidian Sync re-upload (and
/// the file-recovery plugin snapshot) every note each time. `Ok(true)` means
/// written, `Ok(false)` unchanged, `Err` names the path and the I/O error.
fn write_if_changed(path: &Path, content: &str) -> Result<bool, String> {
    if std::fs::read_to_string(path)
        .map(|old| old == content)
        .unwrap_or(false)
    {
        return Ok(false);
    }
    let describe = |error: std::io::Error| format!("{}: {error}", path.display());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(describe)?;
    }
    std::fs::write(path, content).map_err(describe)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_scalars_are_quoted_only_when_needed() {
        assert_eq!(yaml_str("PIXEL-1234"), "PIXEL-1234");
        assert_eq!(yaml_str("dev-csharp"), "dev-csharp");
        // A leading underscore starts no YAML construct, but `_no-ticket` next
        // to `[a, b]` lists reads better quoted, and `off`/`no` are YAML booleans.
        assert_eq!(yaml_str("_no-ticket"), "\"_no-ticket\"");
        assert_eq!(yaml_str("off"), "\"off\"");
        assert_eq!(yaml_str("a: b"), "\"a: b\"");
    }

    #[test]
    fn tags_drop_characters_obsidian_cannot_parse() {
        assert_eq!(tag_safe("dev-csharp"), "dev-csharp");
        assert_eq!(tag_safe("aidp/repo/cheat alerts"), "aidp/repo/cheat-alerts");
        assert_eq!(tag_safe("PIXEL+1234"), "PIXEL-1234");
    }

    // Stage folders repeat across runs, so a bare `[[plan]]` would be ambiguous:
    // links must carry the full vault-relative path.
    #[test]
    fn links_are_vault_absolute_and_drop_the_md_extension() {
        let vault = Path::new("/vault");
        let note = Path::new("/vault/Pipelines/repo/PIXEL-1/run-x/plan/_plan.md");
        assert_eq!(
            link_or_text(vault, note, "plan"),
            "[[Pipelines/repo/PIXEL-1/run-x/plan/_plan|plan]]"
        );
    }

    #[test]
    fn multiline_summaries_cannot_break_the_surrounding_markdown() {
        assert_eq!(inline("a\nb | c"), "a b \\| c");
    }

    #[test]
    fn write_if_changed_leaves_identical_files_untouched() {
        let dir = std::env::temp_dir().join(format!("aidp-obs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("n.md");

        assert_eq!(write_if_changed(&f, "one"), Ok(true));
        let first = std::fs::metadata(&f).unwrap().modified().unwrap();
        assert_eq!(write_if_changed(&f, "one"), Ok(false));
        assert_eq!(std::fs::metadata(&f).unwrap().modified().unwrap(), first);

        assert_eq!(write_if_changed(&f, "two"), Ok(true));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
    }

    #[test]
    fn features_index_splits_active_from_superseded_with_a_replacement_link() {
        let root = std::env::temp_dir().join(format!(
            "aidp-obs-features-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let vault_root = root.join("vault");
        let knowledge_dir = vault_root.join("Knowledge").join("repo");
        let features_dir = crate::knowledge::features_dir(&knowledge_dir);
        std::fs::create_dir_all(&features_dir).unwrap();

        std::fs::write(
            features_dir.join("plafond-de-retrait-v2.md"),
            "---\nfeature: Plafond de retrait v2\nslug: plafond-de-retrait-v2\nstatus: active\n---\n\n# Plafond de retrait v2\n",
        )
        .unwrap();
        std::fs::write(
            features_dir.join("plafond-de-retrait.md"),
            "---\nfeature: Plafond de retrait\nslug: plafond-de-retrait\nstatus: deprecated\nvalid_until: 2026-02-01\nsuperseded_by: plafond-de-retrait-v2\n---\n\n# Plafond de retrait\n",
        )
        .unwrap();

        write_knowledge_features_note(&vault_root, &knowledge_dir, "repo", &SystemClock).unwrap();

        let note = std::fs::read_to_string(vault::index_note(&features_dir)).unwrap();
        assert!(note.contains("## Features actives"));
        assert!(note.contains("## Historique — supersédées"));
        assert!(note.contains("Remplacée par"));

        // The active feature must not appear in the history table, and vice
        // versa — cheaply checked by section-relative position.
        let active_pos = note.find("## Features actives").unwrap();
        let history_pos = note.find("## Historique").unwrap();
        assert!(note[active_pos..history_pos].contains("Plafond de retrait v2"));
        assert!(!note[active_pos..history_pos].contains("Plafond de retrait\n"));
        assert!(note[history_pos..].contains("Plafond de retrait v2")); // as the replacement link

        let _ = std::fs::remove_dir_all(&root);
    }
}
