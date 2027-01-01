use super::*;
use crate::models::terminal_resize_request::TerminalResizeRequest;
use serde_json::json;

#[test]
fn an_out_of_range_size_is_ignored_instead_of_truncated() {
    let size: TerminalResizeRequest = lenient_body(&json!({ "cols": 65546, "rows": 40 }));
    assert_eq!((size.cols, size.rows), (None, Some(40)));
}

#[test]
fn a_body_that_is_not_an_object_reads_as_empty() {
    let size: TerminalResizeRequest = lenient_body(&json!([120, 40]));
    assert_eq!((size.cols, size.rows), (None, None));
}
