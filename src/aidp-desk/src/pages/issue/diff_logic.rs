use crate::api::types::pr::PrThread;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};

pub const FOLD_KEEP: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Hunk,
    Ctx,
    Add,
    Del,
    Note,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

fn hunk_starts(header: &str) -> (u32, u32) {
    let num = |sign: char| {
        header
            .split_whitespace()
            .find_map(|w| w.strip_prefix(sign))
            .and_then(|w| w.split(',').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(1)
    };
    (num('-'), num('+'))
}

pub fn parse(patch: &str) -> Vec<Row> {
    let (mut old, mut new) = (1u32, 1u32);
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
            if t.starts_with("@@") {
                (old, new) = hunk_starts(t);
                return Row {
                    kind: RowKind::Hunk,
                    old: Some(old),
                    new: Some(new),
                    text: t.to_string(),
                };
            }
            let body = |s: &str| s.get(1..).unwrap_or("").to_string();
            let row = if t.starts_with('\\') {
                Row {
                    kind: RowKind::Note,
                    old: None,
                    new: None,
                    text: t.to_string(),
                }
            } else if t.starts_with('+') {
                Row {
                    kind: RowKind::Add,
                    old: None,
                    new: Some(new),
                    text: body(t),
                }
            } else if t.starts_with('-') {
                Row {
                    kind: RowKind::Del,
                    old: Some(old),
                    new: None,
                    text: body(t),
                }
            } else {
                Row {
                    kind: RowKind::Ctx,
                    old: Some(old),
                    new: Some(new),
                    text: body(t),
                }
            };
            if row.old.is_some() {
                old += 1;
            }
            if row.new.is_some() {
                new += 1;
            }
            row
        })
        .collect()
}

pub fn anchor(row: &Row) -> Option<(Side, u32)> {
    match row.kind {
        RowKind::Add | RowKind::Ctx => row.new.map(|n| (Side::Right, n)),
        RowKind::Del => row.old.map(|n| (Side::Left, n)),
        _ => None,
    }
}

pub fn index(rows: &[Row]) -> HashMap<(Side, u32), usize> {
    rows.iter()
        .enumerate()
        .filter_map(|(i, r)| anchor(r).map(|a| (a, i)))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Row(usize),
    Fold(usize, usize),
    Gap(u32),
}

pub fn view(rows: &[Row], expanded: &HashSet<usize>, pinned: &BTreeSet<usize>) -> Vec<Item> {
    let mut out = Vec::with_capacity(rows.len());
    let mut next_new = 1u32;
    let mut i = 0;
    while i < rows.len() {
        let r = &rows[i];
        match r.kind {
            RowKind::Hunk => {
                if let Some(s) = r.new.filter(|s| *s > next_new) {
                    out.push(Item::Gap(s - next_new));
                }
                out.push(Item::Row(i));
                i += 1;
            }
            RowKind::Ctx => {
                let mut j = i;
                while j < rows.len() && rows[j].kind == RowKind::Ctx {
                    j += 1;
                }
                let foldable = j - i > 2 * FOLD_KEEP + 2
                    && !expanded.contains(&(i + FOLD_KEEP))
                    && pinned.range(i..j).next().is_none();
                if foldable {
                    out.extend((i..i + FOLD_KEEP).map(Item::Row));
                    out.push(Item::Fold(i + FOLD_KEEP, j - FOLD_KEEP));
                    out.extend((j - FOLD_KEEP..j).map(Item::Row));
                } else {
                    out.extend((i..j).map(Item::Row));
                }
                next_new = rows[j - 1].new.map_or(next_new, |n| n + 1);
                i = j;
            }
            _ => {
                if let Some(n) = r.new {
                    next_new = n + 1;
                }
                out.push(Item::Row(i));
                i += 1;
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub side: Side,
    pub start: u32,
    pub end: u32,
}

pub fn span(a: (Side, u32), b: (Side, u32)) -> Span {
    let b = if a.0 == b.0 { b } else { a };
    Span {
        side: a.0,
        start: a.1.min(b.1),
        end: a.1.max(b.1),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Draft,
    Published,
    Sent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annotation {
    pub id: u64,
    pub path: String,
    pub side: Side,
    pub start: u32,
    pub end: u32,
    pub text: String,
    pub line_text: String,
    pub status: Status,
    #[serde(default)]
    pub comment_id: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Anchor {
    Same,
    Moved(u32),
    Gone,
}

pub fn reanchor(a: &Annotation, rows: &[Row], idx: &HashMap<(Side, u32), usize>) -> Anchor {
    if idx
        .get(&(a.side, a.end))
        .is_some_and(|i| rows[*i].text == a.line_text)
    {
        return Anchor::Same;
    }
    rows.iter()
        .filter(|r| r.text == a.line_text)
        .filter_map(anchor)
        .filter(|(s, _)| *s == a.side)
        .map(|(_, n)| n)
        .min_by_key(|n| n.abs_diff(a.end))
        .map_or(Anchor::Gone, Anchor::Moved)
}

pub fn effective(a: &Annotation, anchor: &Anchor) -> Option<(u32, u32)> {
    match anchor {
        Anchor::Same => Some((a.start, a.end)),
        Anchor::Moved(n) => {
            let len = a.end - a.start;
            Some((n.saturating_sub(len).max(1), *n))
        }
        Anchor::Gone => None,
    }
}

pub fn pending(anns: &[Annotation]) -> Vec<&Annotation> {
    anns.iter().filter(|a| a.status == Status::Draft).collect()
}

pub fn comment_body(repo: &str, number: u64, a: &Annotation, span: (u32, u32)) -> Value {
    let mut b = json!({
        "repo": repo, "number": number, "path": a.path,
        "line": span.1, "side": a.side, "body": a.text.trim(),
    });
    if span.0 < span.1 {
        b["startLine"] = json!(span.0);
        b["startSide"] = json!(a.side);
    }
    b
}

pub fn thread_ids(comment_ids: &[u64], threads: &[PrThread]) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for id in comment_ids {
        let t = threads
            .iter()
            .find(|t| t.comments.iter().any(|c| c.database_id == Some(*id)))?;
        if !out.contains(&t.thread_id) {
            out.push(t.thread_id.clone());
        }
    }
    Some(out)
}

pub fn shadowed(a: &Annotation, threads: &[PrThread]) -> bool {
    a.status != Status::Draft
        && a.comment_id.is_some_and(|id| {
            threads
                .iter()
                .any(|t| t.comments.iter().any(|c| c.database_id == Some(id)))
        })
}

pub const DIFF_SIZE_MIN: f32 = 10.0;
pub const DIFF_SIZE_MAX: f32 = 22.0;
pub const DIFF_SIZE_DEFAULT: f32 = 13.0;

/// Diff text size kept in [10, 22]; NaN or infinity give the default.
pub fn clamp_diff_size(s: f32) -> f32 {
    if s.is_finite() {
        s.clamp(DIFF_SIZE_MIN, DIFF_SIZE_MAX)
    } else {
        DIFF_SIZE_DEFAULT
    }
}

/// One step of A-/A+ or of the wheel (whole pixels, clamped).
pub fn step_diff_size(s: f32, delta: f32) -> f32 {
    clamp_diff_size((s + delta).round())
}

/// (« + » column, line-number column) widths that follow the font so digits never clip.
pub fn gutter_geom(size: f32) -> (f32, f32) {
    ((size * 1.6).round(), (size * 3.8).round())
}

#[cfg(test)]
mod tests {
    #[test]
    fn diff_size_clamped_and_geometry_follows() {
        assert_eq!(clamp_diff_size(3.0), 10.0);
        assert_eq!(clamp_diff_size(99.0), 22.0);
        assert_eq!(clamp_diff_size(f32::NAN), 13.0);
        assert_eq!(step_diff_size(22.0, 1.0), 22.0);
        assert_eq!(step_diff_size(13.0, -1.0), 12.0);
        let (p, n) = gutter_geom(13.0);
        // five digits of a monospace font (~0.6 em) fit the number column
        assert!(n >= 5.0 * 0.6 * 13.0 + 6.0 && p >= 13.0);
        assert!(gutter_geom(22.0).1 > n);
    }

    use super::*;
    use crate::api::types::pr::ThreadComment;

    const PATCH: &str = "@@ -10,4 +10,5 @@ fn a\n ctx1\n-old\n+new1\n+new2\n ctx2\n\\ No newline at end of file\n@@ -40,2 +45,2 @@\n x\n-y\n+z\n";

    fn ann(side: Side, start: u32, end: u32, text: &str) -> Annotation {
        Annotation {
            id: 1,
            path: "a.rs".into(),
            side,
            start,
            end,
            text: "t".into(),
            line_text: text.into(),
            status: Status::Draft,
            comment_id: None,
        }
    }

    #[test]
    fn numbers_old_and_new() {
        let r = parse(PATCH);
        assert_eq!(
            (r[0].kind, r[0].old, r[0].new),
            (RowKind::Hunk, Some(10), Some(10))
        );
        assert_eq!((r[1].old, r[1].new), (Some(10), Some(10)));
        assert_eq!(
            (r[2].kind, r[2].old, r[2].new),
            (RowKind::Del, Some(11), None)
        );
        assert_eq!((r[3].old, r[3].new), (None, Some(11)));
        assert_eq!((r[4].old, r[4].new), (None, Some(12)));
        assert_eq!((r[5].old, r[5].new), (Some(12), Some(13)));
        assert_eq!(r[6].kind, RowKind::Note);
        assert_eq!((r[7].old, r[7].new), (Some(40), Some(45)));
        assert_eq!(r[8].text, "x");
        assert_eq!(r[10].new, Some(46));
    }

    #[test]
    fn anchors_by_side() {
        let r = parse(PATCH);
        assert_eq!(anchor(&r[2]), Some((Side::Left, 11)));
        assert_eq!(anchor(&r[3]), Some((Side::Right, 11)));
        assert_eq!(anchor(&r[0]), None);
        assert_eq!(anchor(&r[6]), None);
    }

    #[test]
    fn gap_between_hunks_and_before_first() {
        let r = parse(PATCH);
        let v = view(&r, &HashSet::new(), &BTreeSet::new());
        assert_eq!(v[0], Item::Gap(9));
        assert!(v.contains(&Item::Gap(31)));
    }

    #[test]
    fn long_context_folds_unless_pinned_or_expanded() {
        let mut p = String::from("@@ -1,20 +1,20 @@\n");
        for i in 0..20 {
            p.push_str(&format!(" l{i}\n"));
        }
        let r = parse(&p);
        let v = view(&r, &HashSet::new(), &BTreeSet::new());
        assert!(v.contains(&Item::Fold(4, 18)));
        assert_eq!(v.len(), 1 + 6 + 1);
        assert_eq!(view(&r, &HashSet::from([4]), &BTreeSet::new()).len(), 21);
        assert_eq!(view(&r, &HashSet::new(), &BTreeSet::from([10])).len(), 21);
    }

    #[test]
    fn span_orders_and_keeps_one_side() {
        let s = span((Side::Right, 20), (Side::Right, 12));
        assert_eq!((s.start, s.end), (12, 20));
        let s = span((Side::Right, 5), (Side::Left, 99));
        assert_eq!((s.side, s.start, s.end), (Side::Right, 5, 5));
    }

    #[test]
    fn reload_flags_same_moved_gone() {
        let r = parse(PATCH);
        let idx = index(&r);
        assert_eq!(
            reanchor(&ann(Side::Right, 11, 11, "new1"), &r, &idx),
            Anchor::Same
        );
        let moved = ann(Side::Right, 3, 5, "new2");
        let a = reanchor(&moved, &r, &idx);
        assert_eq!(a, Anchor::Moved(12));
        assert_eq!(effective(&moved, &a), Some((10, 12)));
        let gone = ann(Side::Right, 11, 11, "vanished");
        let a = reanchor(&gone, &r, &idx);
        assert_eq!(a, Anchor::Gone);
        assert_eq!(effective(&gone, &a), None);
        assert_eq!(
            reanchor(&ann(Side::Left, 11, 11, "new1"), &r, &idx),
            Anchor::Gone
        );
    }

    #[test]
    fn payload_single_and_range() {
        let a = ann(Side::Right, 11, 12, "new2");
        let b = comment_body("o/r", 7, &a, (11, 12));
        assert_eq!(b["line"], 12);
        assert_eq!(b["startLine"], 11);
        assert_eq!(b["side"], "RIGHT");
        let b = comment_body("o/r", 7, &a, (12, 12));
        assert!(b.get("startLine").is_none());
        assert_eq!(b["path"], "a.rs");
    }

    #[test]
    fn threads_resolve_from_comment_ids() {
        let th = |id: &str, c: u64| PrThread {
            thread_id: id.into(),
            comments: vec![ThreadComment {
                database_id: Some(c),
                ..Default::default()
            }],
            ..Default::default()
        };
        let threads = vec![th("T1", 100), th("T2", 200)];
        assert_eq!(
            thread_ids(&[200, 100], &threads),
            Some(vec!["T2".into(), "T1".into()])
        );
        assert_eq!(thread_ids(&[100, 300], &threads), None);
        let mut a = ann(Side::Right, 1, 1, "x");
        a.status = Status::Sent;
        a.comment_id = Some(100);
        assert!(shadowed(&a, &threads));
        a.status = Status::Draft;
        assert!(!shadowed(&a, &threads));
    }
}
