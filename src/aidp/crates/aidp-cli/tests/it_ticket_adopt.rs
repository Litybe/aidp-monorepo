//! `aidp ticket adopt` help and the epic block appended by `aidp ticket render`.

use crate::common;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_tickets::model::Source;
use common::*;

const TICKET_TEMPLATE: &str = include_str!("fixtures/ticket_adopt/ticket.md");
const KEY_PLACEHOLDER: &str = "{key}";
const SOURCE_PLACEHOLDER: &str = "{source}";
const EXTRA_FRONTMATTER_PLACEHOLDER: &str = "{extra_frontmatter}";

/// Seeds a ticket from the fixture template; GitHub-sourced when extra frontmatter is given.
fn write_ticket(ws: &TempWorkspace, key: &str, extra_frontmatter: &str) {
    let source = if extra_frontmatter.is_empty() {
        Source::Local
    } else {
        Source::Github
    };
    let content = TICKET_TEMPLATE
        .replace(KEY_PLACEHOLDER, key)
        .replace(SOURCE_PLACEHOLDER, source.as_str())
        .replace(EXTRA_FRONTMATTER_PLACEHOLDER, extra_frontmatter);
    let parsed = aidp_tickets::note::parse(&content).expect("fixture parses");
    ticket_store(ws)
        .restore(&parsed.ticket, &parsed.body, &parsed.extra, false)
        .expect("seed the ticket");
}

fn render(ws: &TempWorkspace, key: &str) -> String {
    let output = aidp(ws)
        .arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("render")
        .arg(key)
        .output()
        .expect("run ticket render");
    assert_eq!(output.status.code(), Some(0));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn adopt_help_lists_the_pr_flag() {
    let ws = workspace();
    let output = aidp(&ws)
        .args(["ticket", "adopt", "--help"])
        .output()
        .expect("run adopt --help");
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("--pr"));
}

#[test]
fn render_prints_no_block_for_a_ticket_without_epic() {
    let ws = workspace();
    write_ticket(&ws, "LOC-3", "");

    assert_eq!(render(&ws, "LOC-3"), "Body.\n");
}
