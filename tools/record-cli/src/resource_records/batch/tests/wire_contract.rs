use super::*;

fn parse(op: &str, root: Option<&str>) -> Result<Request, String> {
    let root = root
        .map(|s| format!("path_root: '{s}'\n"))
        .unwrap_or_default();
    Request::parse(&format!("library_id: demo\n{root}operations:\n- {{{op}}}"))
}

const SUCCESSOR: &str = "action: register, request_id: k, successor_of: '42@v1'";
const MAP: &str = "{title: Proposed, tags: [tag]}";

fn reject_metadata(value: &str, reason: Option<&str>) {
    let mut cases = vec![(format!("{SUCCESSOR}, set: {value}"), "set")];
    for selector in ["ref: '42@v1'", "id: '42'"] {
        for (expected, set, field) in [(value, MAP, "expected"), (MAP, value, "set")] {
            cases.push((
                format!("action: metadata-update, {selector}, expected: {expected}, set: {set}"),
                field,
            ));
        }
    }
    for (op, field) in cases {
        let error = parse(&op, None).unwrap_err();
        assert!(
            error.contains("operation 1") && error.contains(reason.unwrap_or(field)),
            "{op}: {error}"
        );
    }
}

#[test]
fn metadata_rejects_positional_sequences_and_scalars() {
    for value in ["[Proposed]", "[Proposed, [tag]]", "[]", "Proposed"] {
        reject_metadata(value, None);
    }
}

#[test]
fn metadata_rejects_explicit_null_container_and_field() {
    reject_metadata("null", None);
    reject_metadata("{title: null}", Some("invalid type"));
}

#[test]
fn metadata_rejects_unknown_map_keys() {
    reject_metadata("{typo: x}", Some("unknown field"));
}

#[test]
fn metadata_accepts_named_fields_and_explicit_empty_lists() {
    let req = parse(&format!("{SUCCESSOR}, set: {MAP}"), None).unwrap();
    assert!(
        matches!(&req.operations()[0], Operation::Successor { set, .. }
        if set.title.as_deref()==Some("Proposed") && set.tags.as_deref()==Some(&["tag".into()]))
    );
    for selector in ["ref: '42@v1'", "id: '42'"] {
        assert!(parse(&format!("action: metadata-update, {selector}, expected: {MAP}, set: {{title: Next, tags: []}}"), None).is_ok());
    }
    assert!(parse(&format!("{SUCCESSOR}, set: {{}}"), None).is_ok());
}

#[test]
fn keyed_operations_serialize_only_the_request_declared_root_for_replay_identity() {
    let auto = "action: register, target_id: auto, request_id: k, source: same.bin, title: Seed";
    for op in [auto, SUCCESSOR] {
        let operation = |root: Option<&str>| {
            let req = parse(op, root).unwrap();
            to_value(&req.operations()[0]).unwrap()
        };
        let original = operation(None);
        assert!(original.get("path_root").is_none());
        for root in [".", "a", "b", "media/inputs"] {
            let mut bound = operation(Some(root));
            assert_eq!(
                bound.as_object_mut().unwrap().shift_remove("path_root"),
                Some(json!(root))
            );
            assert_eq!(bound, original);
        }
        for root in ["/absolute", "D:/absolute"] {
            assert!(parse(op, Some(root)).is_err());
        }
        assert!(parse(&format!("{op}, path_root: forged"), Some("declared")).is_err());
    }
    assert!(Request::parse("[demo, a, [{action: successor, request_id: k, successor_of: '42@v1', path_root: forged}]]").is_err());
}
