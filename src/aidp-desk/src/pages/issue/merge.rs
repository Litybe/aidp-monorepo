//! Acceptance criteria, their results and PR diffs (ports of `merge/criteria.ts` and `merge/diff.ts`).
//! Labels come from the issue body (`- [ ] **CA-1** — ...`); results from `findings.json` / `review.json`
//! (`criteria`) and `playtest.json` (`scenarios`). A criterion without a result stays "unverified".
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CriterionStatus {
    Pass,
    Fail,
    Deferred,
    Unverified,
}

impl CriterionStatus {
    pub fn label(self) -> &'static str {
        match self {
            CriterionStatus::Pass => "réussi",
            CriterionStatus::Fail => "échoué",
            CriterionStatus::Deferred => "reporté au test Unity",
            CriterionStatus::Unverified => "non vérifié",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Criterion {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CriterionResult {
    pub id: String,
    pub status: CriterionStatus,
    pub proof: String,
    /// The status as the stage wrote it.
    pub raw: String,
    /// Where it was read, e.g. `review · review/findings.json`.
    pub source: String,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CriterionRow {
    pub id: String,
    pub label: String,
    pub status: CriterionStatus,
    pub proof: String,
    pub raw: String,
    pub source: String,
    /// False for a criterion only the stages mention (e.g. `IMP-1`).
    pub listed: bool,
}

/// `ca1`, `CA 1`, ` CA-01 ` become `CA-1`; anything else is returned trimmed.
pub fn normalize_id(raw: &str) -> String {
    let t = raw.trim();
    let letters = t.chars().take_while(char::is_ascii_alphabetic).count();
    let rest = &t[letters..];
    let rest = match rest.chars().next() {
        Some(c) if c == '-' || c.is_whitespace() => &rest[c.len_utf8()..],
        _ => rest,
    };
    if letters > 0 && !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
        let n = rest.trim_start_matches('0');
        return format!(
            "{}-{}",
            t[..letters].to_uppercase(),
            if n.is_empty() { "0" } else { n }
        );
    }
    t.to_string()
}

fn hashes(line: &str) -> usize {
    line.chars().take_while(|c| *c == '#').count()
}

/// `## Critères d'acceptation` (any level 1-6, with or without accents / curly apostrophe).
fn is_section_heading(line: &str) -> bool {
    let n = hashes(line);
    if !(1..=6).contains(&n) {
        return false;
    }
    let l = line[n..].trim_start().to_lowercase();
    let Some(r) = l.strip_prefix("crit") else {
        return false;
    };
    let Some(r) = r.strip_prefix('è').or_else(|| r.strip_prefix('e')) else {
        return false;
    };
    let Some(r) = r.strip_prefix("re") else {
        return false;
    };
    let r = r.strip_prefix('s').unwrap_or(r);
    let t = r.trim_start();
    r.len() != t.len()
        && t.strip_prefix('d')
            .and_then(|x| x.strip_prefix('\'').or_else(|| x.strip_prefix('’')))
            .is_some_and(|x| x.starts_with("acceptation"))
}

fn is_any_heading(line: &str) -> bool {
    let n = hashes(line);
    (1..=6).contains(&n) && line[n..].chars().next().is_some_and(char::is_whitespace)
}

fn skip_stars(s: &str) -> &str {
    let n = s.chars().take_while(|c| *c == '*').count().min(2);
    &s[n..]
}

/// `- [ ] **CA-1** — label` → (id, label).
fn parse_item(line: &str) -> Option<(String, String)> {
    let l = line.trim_start();
    let l = l.strip_prefix(['-', '*', '+'])?.trim_start();
    let l = l.strip_prefix('[')?;
    let l = l.strip_prefix([' ', 'x', 'X'])?;
    let l = l.strip_prefix(']')?.trim_start();
    let l = skip_stars(l);
    let letters = l.chars().take_while(char::is_ascii_alphabetic).count();
    if !(1..=6).contains(&letters) {
        return None;
    }
    let after = &l[letters..];
    let sep = after
        .chars()
        .next()
        .filter(|c| *c == '-' || c.is_whitespace())
        .map_or(0, char::len_utf8);
    let after = &after[sep..];
    let digits = after.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let id = &l[..letters + sep + digits];
    let rest = skip_stars(&after[digits..]).trim_start();
    let rest = rest.trim_start_matches(['—', '–', ':', '-']).trim_start();
    Some((id.to_string(), rest.to_string()))
}

fn plain(text: &str) -> String {
    text.replace("**", "")
        .replace('`', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The criteria listed in the issue body, in order. Only the « Critères d'acceptation » section when there is one.
pub fn parse_criteria(body: &str) -> Vec<Criterion> {
    let lines: Vec<&str> = body.lines().collect();
    let scope: &[&str] = match lines.iter().position(|l| is_section_heading(l)) {
        Some(start) => {
            let rest = &lines[start + 1..];
            let end = rest.iter().position(|l| is_any_heading(l));
            &rest[..end.unwrap_or(rest.len())]
        }
        None => &lines,
    };
    let mut out: Vec<Criterion> = Vec::new();
    for line in scope {
        let Some((raw, label)) = parse_item(line) else {
            continue;
        };
        let id = normalize_id(&raw);
        if out.iter().any(|c| c.id == id) {
            continue;
        }
        out.push(Criterion {
            id,
            label: plain(&label),
        });
    }
    out
}

/// Maps the many words the stages use onto the four states. Anything unknown is "unverified".
pub fn normalize_status(raw: Option<&Value>) -> CriterionStatus {
    let Some(Value::String(s)) = raw else {
        return CriterionStatus::Unverified;
    };
    let word = s.replace('\u{fe0f}', "").trim().to_lowercase();
    match word.as_str() {
        "ok" | "pass" | "passed" | "proven" | "proved" | "success" | "succeeded" | "met"
        | "verified" | "done" | "✅" | "✔" | "✓" => CriterionStatus::Pass,
        "fail" | "failed" | "ko" | "error" | "missing" | "not_met" | "unmet" | "❌" | "✖" | "✗" => {
            CriterionStatus::Fail
        }
        "deferred" | "defer" | "reported" | "play_mode" | "playmode" | "unity" | "unity-test"
        | "manual" | "🧪" => CriterionStatus::Deferred,
        _ => CriterionStatus::Unverified,
    }
}

fn as_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" ; "),
        _ => String::new(),
    }
}

/// Parses a JSON file as a stage writes it (Windows tools prepend a BOM). `Null` when unreadable.
pub fn parse_json_text(text: &str) -> Value {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(Value::Null)
}

/// Results of a `findings.json` / `review.json`: its `criteria` array of `{ id, status, proof }`.
pub fn results_from_criteria(json: &Value, source: &str) -> Vec<CriterionResult> {
    let Some(list) = json.get("criteria").and_then(Value::as_array) else {
        return vec![];
    };
    list.iter()
        .filter_map(|e| {
            let id = e.get("id")?.as_str()?;
            let raw = e.get("status").and_then(Value::as_str).unwrap_or("");
            let label = [e.get("criterion"), e.get("label"), e.get("text")]
                .into_iter()
                .map(as_text)
                .find(|t| !t.is_empty());
            Some(CriterionResult {
                id: normalize_id(id),
                status: normalize_status(e.get("status")),
                proof: as_text(e.get("proof")),
                raw: raw.to_string(),
                source: source.to_string(),
                label,
            })
        })
        .collect()
}

fn scenario_criteria(s: &Value) -> Vec<String> {
    let named = s.get("criterion").or_else(|| s.get("criteria"));
    let list: Vec<&Value> = match named {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(v) => vec![v],
        None => vec![],
    };
    let ids: Vec<String> = list
        .into_iter()
        .filter_map(Value::as_str)
        .filter(|t| !t.trim().is_empty())
        .map(normalize_id)
        .collect();
    if !ids.is_empty() {
        return ids;
    }
    // `…ca3…` in the scenario id: `\bca[-_ ]?(\d+)\b`.
    let id = s
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    let b = id.as_bytes();
    let mut i = 0;
    while let Some(p) = id[i..].find("ca") {
        let at = i + p;
        i = at + 2;
        if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_') {
            continue;
        }
        let mut j = at + 2;
        if j < b.len() && matches!(b[j], b'-' | b'_' | b' ') {
            j += 1;
        }
        let start = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > start && (j == b.len() || !(b[j].is_ascii_alphanumeric() || b[j] == b'_')) {
            return vec![format!("CA-{}", &id[start..j])];
        }
    }
    vec![]
}

/// Results of a `playtest.json`: one per criterion, folded from its scenarios. Any failed scenario
/// fails the criterion; it passes only when every scenario passed; skipped ones leave it unverified.
pub fn results_from_playtest(json: &Value, source: &str) -> Vec<CriterionResult> {
    let Some(list) = json.get("scenarios").and_then(Value::as_array) else {
        return vec![];
    };
    type Slot = (String, Vec<CriterionStatus>, Vec<String>, Vec<String>);
    let mut slots: Vec<Slot> = Vec::new();
    for e in list.iter().filter(|e| e.is_object()) {
        let rv = e
            .get("result")
            .filter(|v| v.is_string())
            .or_else(|| e.get("status"));
        let raw = rv.and_then(Value::as_str).unwrap_or("").to_string();
        let proof = [e.get("asserts"), e.get("observed"), e.get("title")]
            .into_iter()
            .map(as_text)
            .find(|t| !t.is_empty())
            .unwrap_or_default();
        for id in scenario_criteria(e) {
            let i = match slots.iter().position(|s| s.0 == id) {
                Some(i) => i,
                None => {
                    slots.push((id, vec![], vec![], vec![]));
                    slots.len() - 1
                }
            };
            slots[i].1.push(normalize_status(rv));
            slots[i].2.push(raw.clone());
            if !proof.is_empty() {
                slots[i].3.push(proof.clone());
            }
        }
    }
    slots
        .into_iter()
        .map(|(id, statuses, raws, proofs)| {
            let status = if statuses.contains(&CriterionStatus::Fail) {
                CriterionStatus::Fail
            } else if statuses.iter().all(|s| *s == CriterionStatus::Pass) {
                CriterionStatus::Pass
            } else {
                CriterionStatus::Unverified
            };
            let mut uniq: Vec<String> = Vec::new();
            for r in raws {
                if !uniq.contains(&r) {
                    uniq.push(r);
                }
            }
            CriterionResult {
                id,
                status,
                proof: proofs.join(" ; "),
                raw: uniq.join(", "),
                source: source.to_string(),
                label: None,
            }
        })
        .collect()
}

/// Reads the results a JSON file holds, whichever stage wrote it.
pub fn results_from_json(json: &Value, source: &str) -> Vec<CriterionResult> {
    let mut v = results_from_criteria(json, source);
    v.extend(results_from_playtest(json, source));
    v
}

/// The files of a run that can carry criterion results.
pub fn is_result_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    matches!(name, "findings.json" | "review.json" | "playtest.json")
}

/// Folds the results of every source, oldest first: the latest word wins, except that a later
/// "unverified" never erases an earlier real answer.
pub fn fold_results(ordered: Vec<CriterionResult>) -> HashMap<String, CriterionResult> {
    let mut out: HashMap<String, CriterionResult> = HashMap::new();
    for mut r in ordered {
        if let Some(prev) = out.get(&r.id) {
            if prev.status != CriterionStatus::Unverified && r.status == CriterionStatus::Unverified
            {
                continue;
            }
            if r.label.is_none() {
                r.label = prev.label.clone();
            }
        }
        out.insert(r.id.clone(), r);
    }
    out
}

fn number_of(id: &str) -> u64 {
    let d: String = id
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    d.parse().unwrap_or(u64::MAX)
}

fn prefix_of(id: &str) -> &str {
    id.trim_end_matches(|c: char| c.is_ascii_digit())
}

/// One row per listed criterion (issue order), then the extra ids only the stages mention.
pub fn build_rows(
    criteria: &[Criterion],
    results: &HashMap<String, CriterionResult>,
) -> Vec<CriterionRow> {
    let mut rows: Vec<CriterionRow> = criteria
        .iter()
        .map(|c| {
            let r = results.get(&c.id);
            CriterionRow {
                id: c.id.clone(),
                label: c.label.clone(),
                status: r.map_or(CriterionStatus::Unverified, |r| r.status),
                proof: r.map(|r| r.proof.clone()).unwrap_or_default(),
                raw: r.map(|r| r.raw.clone()).unwrap_or_default(),
                source: r.map(|r| r.source.clone()).unwrap_or_default(),
                listed: true,
            }
        })
        .collect();
    let mut extras: Vec<&CriterionResult> = results
        .values()
        .filter(|r| !criteria.iter().any(|c| c.id == r.id))
        .collect();
    extras.sort_by(|a, b| {
        prefix_of(&a.id)
            .cmp(prefix_of(&b.id))
            .then(number_of(&a.id).cmp(&number_of(&b.id)))
    });
    rows.extend(extras.into_iter().map(|r| CriterionRow {
        id: r.id.clone(),
        label: r.label.clone().unwrap_or_default(),
        status: r.status,
        proof: r.proof.clone(),
        raw: r.raw.clone(),
        source: r.source.clone(),
        listed: false,
    }));
    rows
}

/// Counts per status: pass, fail, deferred, unverified.
pub fn count_statuses(rows: &[CriterionRow]) -> [usize; 4] {
    let mut c = [0; 4];
    for r in rows {
        c[match r.status {
            CriterionStatus::Pass => 0,
            CriterionStatus::Fail => 1,
            CriterionStatus::Deferred => 2,
            CriterionStatus::Unverified => 3,
        }] += 1;
    }
    c
}

// ---------- diff ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    Add,
    Del,
    Hunk,
    Ctx,
    Note,
}

/// Lines shown before the « afficher tout » button.
pub const DIFF_LINE_CAP: usize = 400;
/// A file with more changed lines than this starts folded.
pub const FOLD_ABOVE_LINES: u64 = 80;
/// Changed lines shown open in total; the files after that start folded.
pub const OPEN_BUDGET_LINES: u64 = 300;
/// Files listed before the « afficher les autres » button.
pub const FILE_CAP: usize = 60;
/// Result images shown before the « afficher les autres » button.
pub const IMAGE_CAP: usize = 8;

pub fn parse_diff(patch: &str) -> Vec<(DiffKind, &str)> {
    let mut lines: Vec<&str> = patch
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines
        .into_iter()
        .map(|t| {
            let kind = if t.starts_with("@@") {
                DiffKind::Hunk
            } else if t.starts_with('\\') {
                DiffKind::Note
            } else if t.starts_with('+') {
                DiffKind::Add
            } else if t.starts_with('-') {
                DiffKind::Del
            } else {
                DiffKind::Ctx
            };
            (kind, t)
        })
        .collect()
}

/// Which files start open: small ones, until the open budget is spent.
pub fn initial_open(sizes: &[(u64, u64)]) -> Vec<bool> {
    let mut spent = 0;
    sizes
        .iter()
        .map(|(a, d)| {
            let size = a + d;
            if size > FOLD_ABOVE_LINES || spent + size > OPEN_BUDGET_LINES {
                return false;
            }
            spent += size;
            true
        })
        .collect()
}

fn ext(path: &str) -> String {
    path.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

pub fn is_image_path(path: &str) -> bool {
    matches!(ext(path).as_str(), "png" | "gif" | "webp" | "jpg" | "jpeg")
}

pub fn is_binary_path(path: &str) -> bool {
    is_image_path(path)
        || matches!(
            ext(path).as_str(),
            "aseprite"
                | "ase"
                | "psd"
                | "ogg"
                | "wav"
                | "mp3"
                | "mp4"
                | "ttf"
                | "otf"
                | "dll"
                | "zip"
                | "fbx"
                | "bin"
        )
}

pub fn status_word(s: &str) -> &str {
    match s {
        "added" => "ajouté",
        "removed" => "supprimé",
        "modified" | "changed" => "modifié",
        "renamed" => "renommé",
        "copied" => "copié",
        s => s,
    }
}

/// Whole-number zoom that fits the box: pixels stay square and crisp. 1 for an image already big.
pub fn zoom_for(width: f32, height: f32, box_w: f32, box_h: f32) -> f32 {
    if width <= 0.0 || height <= 0.0 {
        return 1.0;
    }
    (box_w / width).min(box_h / height).floor().clamp(1.0, 24.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const BODY: &str = "# GH-279 - feat(art): cadre\n\n## Description technique\n- [ ] **FAUX-1** — dans une autre section\n\n## Critères d'acceptation\n\n- [ ] **CA-1** — Étant donné `pause_frame.aseprite`, alors le canevas fait **24x24**.\n- [x] **CA-2**: la liste est vide.\n- [ ] **CA-3** - un tiret simple\n* [ ] CA-04 sans gras\n- [ ] **CA-1** — doublon ignoré\n\n## Scénarios de test\n- [ ] **CA-9** — hors section\n";

    fn c(id: &str, label: &str) -> Criterion {
        Criterion {
            id: id.into(),
            label: label.into(),
        }
    }

    #[test]
    fn criteria_of_the_acceptance_section_only() {
        assert_eq!(
            parse_criteria(BODY),
            vec![
                c(
                    "CA-1",
                    "Étant donné pause_frame.aseprite, alors le canevas fait 24x24."
                ),
                c("CA-2", "la liste est vide."),
                c("CA-3", "un tiret simple"),
                c("CA-4", "sans gras"),
            ]
        );
    }

    #[test]
    fn no_section_reads_the_whole_body() {
        assert_eq!(
            parse_criteria("- [ ] **CA-1** — seul"),
            vec![c("CA-1", "seul")]
        );
        assert!(parse_criteria("rien ici").is_empty());
        assert_eq!(
            parse_criteria("### Criteres d’acceptation\n- [ ] CA-2 x\n"),
            vec![c("CA-2", "x")]
        );
    }

    #[test]
    fn ids_are_normalized() {
        assert_eq!(normalize_id("ca1"), "CA-1");
        assert_eq!(normalize_id(" CA 01 "), "CA-1");
        assert_eq!(normalize_id("IMP-3"), "IMP-3");
        assert_eq!(normalize_id("pas un id"), "pas un id");
    }

    #[test]
    fn status_words() {
        for w in ["ok", "pass", "proven", "proved", "✅"] {
            assert_eq!(normalize_status(Some(&json!(w))), CriterionStatus::Pass);
        }
        for w in ["fail", "failed", "missing", "❌"] {
            assert_eq!(normalize_status(Some(&json!(w))), CriterionStatus::Fail);
        }
        for w in ["deferred", "play_mode", "🧪"] {
            assert_eq!(normalize_status(Some(&json!(w))), CriterionStatus::Deferred);
        }
        for w in [
            "partial",
            "⚠️",
            "not_verifiable",
            "skipped",
            "",
            "peut-être",
        ] {
            assert_eq!(
                normalize_status(Some(&json!(w))),
                CriterionStatus::Unverified
            );
        }
        assert_eq!(normalize_status(None), CriterionStatus::Unverified);
        assert_eq!(
            normalize_status(Some(&json!(1))),
            CriterionStatus::Unverified
        );
    }

    #[test]
    fn criteria_of_a_findings_file_bom_included() {
        let j = parse_json_text("\u{feff}{\"criteria\":[{\"id\":\"CA-1\",\"status\":\"ok\",\"proof\":\"24x24\"},{\"id\":\"CA-6\",\"status\":\"deferred\",\"proof\":\"Unity\"},{\"status\":\"ok\"}]}");
        let r = results_from_criteria(&j, "review · review/findings.json");
        let v: Vec<_> = r
            .iter()
            .map(|r| (r.id.as_str(), r.status, r.proof.as_str()))
            .collect();
        assert_eq!(
            v,
            vec![
                ("CA-1", CriterionStatus::Pass, "24x24"),
                ("CA-6", CriterionStatus::Deferred, "Unity")
            ]
        );
        assert_eq!(r[0].source, "review · review/findings.json");
    }

    #[test]
    fn playtest_scenarios_fold_per_criterion() {
        let j = json!({"scenarios": [
            {"id": "issue-12-ca1", "criterion": "CA-1", "result": "pass", "asserts": ["hp = 10"]},
            {"id": "issue-12-ca1b", "criterion": "CA-1", "result": "fail", "asserts": ["hp = 9"]},
            {"id": "issue-12-ca2", "criterion": "CA-2", "result": "pass"},
            {"id": "issue-12-ca3", "criterion": "CA-3", "result": "skipped"},
            {"id": "issue-12-ca4", "result": "pass"}]});
        let by: HashMap<_, _> = results_from_playtest(&j, "test")
            .into_iter()
            .map(|r| (r.id.clone(), r))
            .collect();
        assert_eq!(by["CA-1"].status, CriterionStatus::Fail);
        assert_eq!(by["CA-1"].proof, "hp = 10 ; hp = 9");
        assert_eq!(by["CA-2"].status, CriterionStatus::Pass);
        assert_eq!(by["CA-3"].status, CriterionStatus::Unverified);
        assert_eq!(by["CA-4"].status, CriterionStatus::Pass);
    }

    #[test]
    fn non_result_files_are_ignored() {
        assert!(results_from_criteria(&json!({"nothing": 1}), "s").is_empty());
        assert!(results_from_playtest(&Value::Null, "s").is_empty());
        assert!(is_result_file("review/findings.json"));
        assert!(is_result_file("test/playtest.json"));
        assert!(!is_result_file("prepare/context.json"));
    }

    fn res(id: &str, status: CriterionStatus, label: Option<&str>) -> CriterionResult {
        CriterionResult {
            id: id.into(),
            status,
            proof: format!("{id} {status:?}"),
            raw: String::new(),
            source: "s".into(),
            label: label.map(Into::into),
        }
    }

    #[test]
    fn latest_answer_wins_but_unverified_never_erases() {
        use CriterionStatus::*;
        let f = fold_results(vec![
            res("CA-1", Fail, None),
            res("CA-1", Pass, None),
            res("CA-2", Pass, None),
            res("CA-2", Unverified, None),
            res("CA-3", Deferred, None),
            res("CA-3", Pass, None),
        ]);
        assert_eq!(f["CA-1"].status, Pass);
        assert_eq!(f["CA-2"].status, Pass);
        assert_eq!(f["CA-3"].status, Pass);
    }

    #[test]
    fn rows_list_issue_criteria_first_then_stage_only_ids() {
        use CriterionStatus::*;
        let crit = vec![c("CA-1", "un"), c("CA-2", "deux"), c("CA-3", "trois")];
        let rows = build_rows(
            &crit,
            &fold_results(vec![
                res("CA-1", Pass, None),
                res("IMP-2", Pass, None),
                res("IMP-1", Fail, Some("import")),
            ]),
        );
        let v: Vec<_> = rows
            .iter()
            .map(|r| (r.id.as_str(), r.status, r.listed))
            .collect();
        assert_eq!(
            v,
            vec![
                ("CA-1", Pass, true),
                ("CA-2", Unverified, true),
                ("CA-3", Unverified, true),
                ("IMP-1", Fail, false),
                ("IMP-2", Pass, false)
            ]
        );
        assert_eq!(rows[1].proof, "");
        assert_eq!(count_statuses(&rows), [2, 1, 0, 2]);
    }

    #[test]
    fn diff_lines_are_typed() {
        let k: Vec<_> = parse_diff("@@ -1,2 +1,2 @@\n a\n-b\n+c\n\\ No newline at end of file\n")
            .into_iter()
            .map(|l| l.0)
            .collect();
        assert_eq!(
            k,
            vec![
                DiffKind::Hunk,
                DiffKind::Ctx,
                DiffKind::Del,
                DiffKind::Add,
                DiffKind::Note
            ]
        );
    }

    #[test]
    fn small_files_open_until_the_budget_is_spent() {
        let s = |a| (a, 0);
        assert_eq!(
            initial_open(&[s(10), s(500), s(81), s(70), s(70), s(70), s(70), s(70)]),
            vec![true, false, false, true, true, true, true, false]
        );
    }

    #[test]
    fn images_binaries_and_zoom() {
        assert!(is_image_path("Assets/a/pause_frame.PNG"));
        assert!(!is_image_path("a.aseprite"));
        assert!(is_binary_path("a.aseprite"));
        assert!(!is_binary_path("Assets/Foo.cs"));
        assert_eq!(zoom_for(24.0, 24.0, 480.0, 360.0), 15.0);
        assert_eq!(zoom_for(32.0, 32.0, 300.0, 360.0), 9.0);
        assert_eq!(zoom_for(2000.0, 1000.0, 480.0, 360.0), 1.0);
        assert_eq!(zoom_for(0.0, 0.0, 480.0, 360.0), 1.0);
        assert_eq!(status_word("renamed"), "renommé");
    }
}
