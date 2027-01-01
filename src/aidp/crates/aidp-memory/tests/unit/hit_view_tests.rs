use super::*;
use crate::models::enums::source::Source;
use crate::models::enums::via::Via;

#[test]
fn a_view_prints_the_line_range_and_rounds_the_score() {
    let view = HitView::from(&Hit {
        id: "a".to_string(),
        source: Source::Knowledge,
        path: "Docs/a.md".to_string(),
        line_start: 3,
        line_end: 9,
        title: "A".to_string(),
        score: 0.123_456,
        text: "x".to_string(),
        via: Via::Bm25,
    });
    assert_eq!(view.lines, "L3-L9");
    assert_eq!(view.citation, "Docs/a.md:L3-L9");
    assert_eq!(view.source, "knowledge");
    assert!((view.score - 0.123).abs() < f64::EPSILON);
}
