#[test]
fn queue_items_never_contain_the_answer() {
    let doc = serde_json::to_value(open_cloze_server::openapi()).unwrap();
    let props = doc["components"]["schemas"]["PracticeItem"]["properties"]
        .as_object()
        .unwrap();
    assert!(!props.contains_key("answer") && !props.contains_key("sentence"));
    for path in [
        "/api/me",
        "/api/practice/summary",
        "/api/practice/queue",
        "/api/practice/attempts",
        "/api/practice/more-new",
        "/api/settings",
    ] {
        assert!(doc["paths"].get(path).is_some(), "{path} missing");
    }
}
