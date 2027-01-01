use super::*;

#[test]
fn patch_body_prefers_the_scope_object() {
    let body: PatchBody = serde_json::from_value(json!({
        "title": "t", "paths": ["a/**"], "scope": { "paths": ["b/**"], "route": "code" }
    }))
    .unwrap();
    let patch: MemoryPatch = body.into();
    assert_eq!(patch.paths, Some(vec!["b/**".to_string()]));
    assert_eq!(patch.route, Some(Route::Code));
    assert_eq!(patch.title.as_deref(), Some("t"));
}

#[test]
fn filter_rejects_an_unknown_status() {
    let query = HashMap::from([("status".to_string(), "bogus".to_string())]);
    assert_eq!(parse_filter(&query).unwrap_err().0, STATUS_BAD_REQUEST);
}

#[test]
fn memory_errors_map_to_http_codes() {
    assert_eq!(memory_failure(MemoryError::NotFound("x".into())).0, 404);
    assert_eq!(memory_failure(MemoryError::Conflict("x".into())).0, 409);
    assert_eq!(memory_failure(MemoryError::Invalid("x".into())).0, 400);
    let json = serde_json::from_str::<Value>("{").unwrap_err();
    assert_eq!(memory_failure(MemoryError::Json(json)).0, 400);
    assert_eq!(memory_failure(MemoryError::Embedding("down".into())).0, 500);
}
