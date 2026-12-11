use photocraft_engine::Session;
use serde_json::json;

#[test]
fn invalid_backend_requests_preserve_the_selection_and_document() {
    let mut s = Session::new();
    s.execute("file.new", json!({"width":32,"height":32})).unwrap();
    s.execute("select.rect", json!({"x":4,"y":4,"width":12,"height":12})).unwrap();
    let before = s.active().unwrap().doc.clone();
    for id in ["select.subject", "layer.removeBackground"] {
        for p in [json!({"engine":"unknown"}), json!({"device":"unknown"}), json!({"engine":true})] {
            assert!(s.execute(id, p).is_err());
            assert!(std::sync::Arc::ptr_eq(&before, &s.active().unwrap().doc));
        }
    }
}

#[test]
fn model_lifecycle_does_not_require_a_document_or_load_weights() {
    let mut s = Session::new();
    let status = s.execute("models.subject.status", json!({})).unwrap();
    assert_eq!(status["loaded"], false);
    s.execute("models.subject.configure", json!({})).unwrap();
    let status = s.execute("models.subject.unload", json!({})).unwrap();
    assert_eq!(status["loaded"], false);
    assert!(s.active().is_none());
}

#[test]
fn changing_model_is_lazy_and_invalid_choices_preserve_the_current_choice() {
    let mut s = Session::new();
    s.execute("models.subject.configure", json!({"model":"lite"})).unwrap();
    for params in [json!({"model":"unknown"}), json!({"model":true}), json!({"model":null})] {
        assert!(s.execute("models.subject.configure", params).is_err());
        let status = s.execute("models.subject.status", json!({})).unwrap();
        assert_eq!(status["model"], "lite");
        assert_eq!(status["loaded"], false);
    }
    let full = s.execute("models.subject.configure", json!({"model":"full"})).unwrap();
    assert_eq!(full["model"], "full");
    assert_eq!(full["loaded"], false);
    assert!(s.active().is_none());
    let lite = s.execute("models.subject.configure", json!({"model":"lite"})).unwrap();
    assert_eq!(lite["model"], "lite");
    assert_eq!(lite["loaded"], false);
}
