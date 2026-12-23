use super::*;
use crate::models::gh_args::DIFF_SIDE;
use crate::models::ticket_args::{PRIORITY, STATUS};
use aidp_tickets::model::{Priority, Status};
use clap::{Arg, Command};

const VALUE: &str = "value";

fn read<T: Copy + Send + Sync + 'static>(choices: Choices<T>, typed: &str) -> Result<T, String> {
    Command::new("test")
        .arg(Arg::new(VALUE).long(VALUE).value_parser(choices))
        .try_get_matches_from(["test", "--value", typed])
        .map(|matches| *matches.get_one::<T>(VALUE).unwrap())
        .map_err(|error| error.to_string())
}

#[test]
fn the_command_line_reads_the_spellings_of_the_api() {
    for typed in ["in-progress", "in_progress", "InProgress"] {
        assert_eq!(read(STATUS, typed), Ok(Status::InProgress), "{typed}");
    }
    assert_eq!(read(STATUS, "canceled"), Ok(Status::Cancelled));
    assert_eq!(read(PRIORITY, "P5"), Ok(Priority::Lowest));
}

#[test]
fn an_unknown_value_lists_the_accepted_ones() {
    let error = read(STATUS, "bogus").unwrap_err();
    assert!(error.contains("invalid value 'bogus'"), "{error}");
    assert!(
        error.contains("[possible values: todo, queued, in-progress"),
        "{error}"
    );
}

#[test]
fn an_exact_list_takes_no_other_spelling() {
    assert!(read(DIFF_SIDE, "RIGHT").is_ok());
    assert!(read(DIFF_SIDE, "right").is_err());
}
