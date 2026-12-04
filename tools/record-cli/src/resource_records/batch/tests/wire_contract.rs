use super::*;

fn parse(op: &str, root: Option<&str>) -> Result<Request, String> {
    let root = root
        .map(|s| format!("path_root: '{s}'\n"))
        .unwrap_or_default();
    Request::parse(&format!("library_id: demo\n{root}operations:\n- {{{op}}}"))
}

const SUCCESSOR: &str = "action: register, request_id: k, successor_of: '42@v1'";

#[test]
fn metadata_rejects_positional_sequences_and_scalars() {
    let error = parse(&format!("{SUCCESSOR}, set: [Proposed, [tag]]"), None).unwrap_err();
    assert!(
        error.contains("operation 1") && error.contains("set must be a YAML mapping"),
        "{error}"
    );
}

#[test]
fn metadata_rejects_explicit_null_container_and_field() {
    let op = "action: metadata-update, ref: '42@v1', expected: {title: Original}";
    for (value, reason) in [("null", "set"), ("{title: null}", "invalid type")] {
        let error = parse(&format!("{op}, set: {value}"), None).unwrap_err();
        assert!(
            error.contains("operation 1") && error.contains(reason),
            "{error}"
        );
    }
}

#[test]
fn metadata_accepts_named_fields_and_explicit_empty_lists() {
    let req = parse(
        &format!("{SUCCESSOR}, set: {{title: Proposed, tags: []}}"),
        None,
    )
    .unwrap();
    assert!(
        matches!(&req.operations()[0], Operation::Successor { set, .. }
        if set.title.as_deref()==Some("Proposed") && set.tags.as_deref()==Some(&[]))
    );
}

#[test]
fn keyed_operations_serialize_only_the_request_declared_root_for_replay_identity() {
    let original = to_value(&parse(SUCCESSOR, None).unwrap().operations()[0]).unwrap();
    assert!(original.get("path_root").is_none());
    let root = "media/inputs";
    let mut bound = to_value(&parse(SUCCESSOR, Some(root)).unwrap().operations()[0]).unwrap();
    assert_eq!(
        bound.as_object_mut().unwrap().shift_remove("path_root"),
        Some(json!(root))
    );
    assert_eq!(bound, original);
    assert!(parse(SUCCESSOR, Some("/absolute")).is_err());
    assert!(parse(&format!("{SUCCESSOR}, path_root: forged"), Some(root)).is_err());
}
