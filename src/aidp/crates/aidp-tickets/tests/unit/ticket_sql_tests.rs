use super::*;

fn columns() -> String {
    TICKET_HOT_COLUMNS.join(", ")
}

#[test]
fn every_statement_lists_the_hot_columns_in_order() {
    let placeholders: Vec<String> = (1..=TICKET_HOT_COLUMNS.len() + 1)
        .map(|position| format!("?{position}"))
        .collect();
    let inserted = format!("(key, {}) VALUES ({})", columns(), placeholders.join(", "));
    assert!(INSERT_TICKET.ends_with(&inserted));
    assert!(IMPORT_TICKET.ends_with(&inserted));
    let selected = format!("SELECT num, {}, detail_purged FROM tickets", columns());
    assert!(SELECT_TICKET_HOT.starts_with(&selected));
    assert_eq!(TICKET_HOT_COLUMNS[ARCHIVED_COLUMN], "archived");
}
