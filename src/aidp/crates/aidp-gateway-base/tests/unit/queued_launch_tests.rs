use super::QueuedLaunch;
use crate::models::enums::queue_reason::QueueReason;
use crate::models::origin::Origin;
use serde_json::json;

fn launch() -> QueuedLaunch {
    QueuedLaunch {
        id: "q1".into(),
        project_id: "p1".into(),
        project_name: "demo".into(),
        template_id: None,
        target: None,
        engine: "native".into(),
        priority: 2,
        status: "queued".into(),
        queued_at: "2026-01-01T00:00:00Z".into(),
        origin: Origin::new("api"),
        workspace_key: Some("p1:ticket".into()),
        reason: None,
        request: json!({ "secret": true }),
    }
}

#[test]
fn public_shape_omits_the_request_and_absent_fields() {
    assert_eq!(
        launch().public().to_string(),
        r#"{"engine":"native","id":"q1","origin":{"kind":"api"},"priority":2,"projectId":"p1","projectName":"demo","queuedAt":"2026-01-01T00:00:00Z","status":"queued"}"#
    );
    let full = QueuedLaunch {
        template_id: Some("dev".into()),
        target: Some("GH-1".into()),
        reason: Some(QueueReason::WorkspaceBusy),
        ..launch()
    };
    assert_eq!(
        full.public().to_string(),
        r#"{"engine":"native","id":"q1","origin":{"kind":"api"},"priority":2,"projectId":"p1","projectName":"demo","queuedAt":"2026-01-01T00:00:00Z","reason":"workspace-busy","status":"queued","target":"GH-1","templateId":"dev"}"#
    );
}
