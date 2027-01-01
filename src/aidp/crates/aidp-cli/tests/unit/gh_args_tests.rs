use super::*;

#[test]
fn every_gh_argument_value_is_listed_under_its_wire_spelling() {
    let bots: Vec<_> = BOTS.listed.iter().map(|c| (c.0, c.2)).collect();
    assert_eq!(bots, BotsFilter::ALL.map(|value| (value.as_str(), value)));
    let sides: Vec<_> = DIFF_SIDE.listed.iter().map(|c| (c.0, c.2)).collect();
    assert_eq!(sides, DiffSide::ALL.map(|value| (value.as_str(), value)));
    let events: Vec<_> = REVIEW_EVENT.listed.iter().map(|c| (c.0, c.2)).collect();
    assert_eq!(
        events,
        ReviewEvent::ALL.map(|value| (value.as_str(), value))
    );
}
