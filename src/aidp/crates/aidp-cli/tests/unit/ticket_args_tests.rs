use super::*;
use std::fmt::Debug;
use std::str::FromStr;

/// The help lists each value under a name the domain reads back as that value.
fn assert_listed_names_are_read_back<T>(choices: Choices<T>, count: usize)
where
    T: FromStr + PartialEq + Debug,
{
    assert_eq!(choices.listed.len(), count);
    for (name, _, value) in choices.listed {
        assert_eq!(name.parse::<T>().ok().as_ref(), Some(value), "{name}");
    }
}

#[test]
fn every_listed_ticket_value_is_a_domain_spelling() {
    assert_listed_names_are_read_back(STATUS, 7);
    assert_listed_names_are_read_back(PRIORITY, 5);
    assert_listed_names_are_read_back(SOURCE, 2);
    assert_listed_names_are_read_back(ISSUE_TYPE, 4);
    assert_listed_names_are_read_back(TRACK, 4);
}

#[test]
fn the_help_lists_every_variant_of_the_closed_ticket_sets() {
    assert_eq!(
        STATUS.listed.iter().map(|c| c.2).collect::<Vec<_>>(),
        Status::ALL
    );
    assert_eq!(
        PRIORITY.listed.iter().map(|c| c.2).collect::<Vec<_>>(),
        Priority::ALL
    );
    assert_eq!(
        SOURCE.listed.iter().map(|c| c.2).collect::<Vec<_>>(),
        Source::ALL
    );
    assert_eq!(
        ISSUE_TYPE.listed.iter().map(|c| c.2).collect::<Vec<_>>(),
        IssueType::ALL
    );
    assert_eq!(
        TRACK.listed.iter().map(|c| c.2).collect::<Vec<_>>(),
        Track::ALL
    );
}
