use super::*;
use crate::models::add_project_request::AddProjectRequest;
use crate::models::bug_reading::BugReading;
use crate::models::import_projects_request::ImportProjectsRequest;
use crate::models::memory_merge_request::MemoryMergeRequest;
use crate::models::rearm_reading::RearmReading;
use crate::models::reindex_request::ReindexRequest;
use crate::models::session_model_request::SessionModelRequest;
use crate::models::start_ticket_request::StartTicketRequest;
use crate::models::terminal_resize_request::TerminalResizeRequest;
use crate::models::ticket_cancel_request::TicketCancelRequest;
use crate::models::ticket_complexity_request::TicketComplexityRequest;
use crate::models::ticket_route_request::TicketRouteRequest;
use crate::models::ticket_status_request::TicketStatusRequest;
use serde_json::{json, Value};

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

#[test]
fn a_partial_or_mistyped_stage_output_reads_field_by_field() {
    let rearmed = |body: Value| lenient_body::<RearmReading>(&body).rearmed != Some(false);
    assert!(rearmed(json!({})));
    assert!(!rearmed(json!({ "rearmed": false })));
    assert!(rearmed(json!({ "rearmed": "no" })));

    let capped: BugReading = lenient_body(&json!({ "capped": true }));
    assert_eq!((capped.capped, capped.number), (Some(true), None));
    let raised: BugReading = lenient_body(&json!({ "number": 300, "capped": "no" }));
    assert_eq!((raised.capped, raised.number), (None, Some(300)));
}

#[test]
fn a_mistyped_ticket_field_takes_its_default_and_spares_the_others() {
    let read: TicketStatusRequest = lenient_body(&json!({
        "status": "done", "reason": 1, "force": "yes", "phase": []
    }));
    assert_eq!(
        (
            read.status.as_deref(),
            read.reason.as_deref(),
            read.force,
            read.phase.as_deref()
        ),
        (Some("done"), None, false, None)
    );
    let read: TicketStatusRequest = lenient_body(&json!({
        "status": 1, "reason": "r", "force": true, "phase": "p"
    }));
    assert_eq!(
        (
            read.status.as_deref(),
            read.reason.as_deref(),
            read.force,
            read.phase.as_deref()
        ),
        (None, Some("r"), true, Some("p"))
    );
    let read: StartTicketRequest = lenient_body(&json!({
        "force": true, "service": 1, "template": {}, "track": false, "flow": "f"
    }));
    assert_eq!(
        (
            read.force,
            read.service.as_deref(),
            read.template.as_deref(),
            read.track.as_deref(),
            read.flow.as_deref(),
        ),
        (true, None, None, None, Some("f"))
    );
    let read: StartTicketRequest = lenient_body(&json!({
        "force": "yes", "service": "s", "template": "t", "track": "k", "flow": 1
    }));
    assert_eq!(
        (
            read.force,
            read.service.as_deref(),
            read.template.as_deref(),
            read.track.as_deref(),
            read.flow.as_deref(),
        ),
        (false, Some("s"), Some("t"), Some("k"), None)
    );
    let read: TicketRouteRequest = lenient_body(&json!({ "service": "s", "template": 1 }));
    assert_eq!(
        (read.service.as_deref(), read.template.as_deref()),
        (Some("s"), None)
    );
    let read: TicketRouteRequest = lenient_body(&json!({ "service": 1, "template": "t" }));
    assert_eq!(
        (read.service.as_deref(), read.template.as_deref()),
        (None, Some("t"))
    );
}

#[test]
fn a_mistyped_index_or_model_field_takes_its_default_and_spares_the_others() {
    let read: ReindexRequest = lenient_body(&json!({ "source": 1, "full": true }));
    assert_eq!((read.source.as_deref(), read.full), (None, true));
    let read: ReindexRequest = lenient_body(&json!({ "source": "s", "full": "yes" }));
    assert_eq!((read.source.as_deref(), read.full), (Some("s"), false));
    let read: SessionModelRequest = lenient_body(&json!({ "model": 1, "effort": "high" }));
    assert_eq!(
        (read.model.as_deref(), read.effort.as_deref()),
        (None, Some("high"))
    );
    let read: SessionModelRequest = lenient_body(&json!({ "model": "m", "effort": 1 }));
    assert_eq!(
        (read.model.as_deref(), read.effort.as_deref()),
        (Some("m"), None)
    );
}

#[test]
fn a_mistyped_only_field_reads_as_absent() {
    let add: AddProjectRequest = lenient_body(&json!({ "path": 1 }));
    assert_eq!(add.path, None);
    let import: ImportProjectsRequest = lenient_body(&json!({ "projects": [1] }));
    assert!(import.projects.is_empty());
    let merge: MemoryMergeRequest = lenient_body(&json!({ "into": 1 }));
    assert_eq!(merge.into, None);
    let cancel: TicketCancelRequest = lenient_body(&json!({ "reason": 1 }));
    assert_eq!(cancel.reason, None);
    let size: TicketComplexityRequest = lenient_body(&json!({ "complexity": 1 }));
    assert_eq!(size.complexity, None);
}
