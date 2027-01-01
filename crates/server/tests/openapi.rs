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
        "/api/health",
    ] {
        assert!(doc["paths"].get(path).is_some(), "{path} missing");
    }
}

#[test]
fn routes_that_read_input_document_a_400() {
    let doc = serde_json::to_value(open_cloze_server::openapi()).unwrap();
    for (path, method) in [
        ("/api/practice/queue", "get"),
        ("/api/practice/attempts", "post"),
        ("/api/settings", "patch"),
    ] {
        let response = &doc["paths"][path][method]["responses"]["400"];
        let text = response["description"].as_str().unwrap_or_default();
        assert!(text.contains("invalid_request"), "{method} {path}");
    }
}
