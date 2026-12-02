use super::*;

fn parse(op: &str) -> Result<Request, String> {
    Request::parse(&format!("library_id: demo\noperations:\n- {{{op}}}"))
}

#[test]
fn strict_public_variants_keep_request_identity_and_source_rules_separate() {
    assert!(parse("action: register, request_id: 'batch:foo:1', successor_of: '42@v1'").is_ok());
    let successor =
        parse("action: register, request_id: k, successor_of: '42@v1', set: {tags: []}").unwrap();
    assert!(matches!(&successor.operations()[0], Operation::Successor {
        set, make_current: false, source: None, target_id: None, ..
    } if set.tags.as_deref() == Some(&[])));
    let exact =
        parse("action: metadata-update, ref: '42@v1', expected: {title: ok}, set: {title: ok}")
            .unwrap();
    assert!(
        matches!(&exact.operations()[0], Operation::MetadataUpdateRef { reference, .. } if reference=="42@v1")
    );
    let first = "action: register, request_id: k, target_id: auto, title: first, source: file";
    assert!(
        matches!(&parse(first).unwrap().operations()[0], Operation::RegisterAuto { metadata,.. } if metadata.title.as_deref()==Some("first"))
    );
    for invalid in [
        format!("{first}, ref: '42@v1'"),
        first.replace("target_id: auto", "target_id: '73'"),
        first.replace("request_id: k, ", ""),
        first.replace("title: first, ", ""),
        first.replace("source: file", "source: ../elsewhere"),
        "action: metadata-update, ref: 'A@v1/main', expected: {tags: []}, set: {tags: []}".into(),
        "action: metadata-update, ref: 'A@v1', id: A, expected: {tags: []}, set: {tags: []}".into(),
        "action: metadata-update, ref: 'A@v1', expected: {title: ok}, set: {tags: []}".into(),
    ] {
        assert!(parse(&invalid).is_err(), "{invalid}");
    }
    let minimal = "action: register, successor_of: '42@v1', request_id: k";
    for extra in [
        "ref: '42@v2'",
        "target_id: 73",
        "target_id: '00'",
        "source: null",
        "replace_member: main",
        "expected_sha256: abcd",
        "make_current: null",
    ] {
        assert!(parse(&format!("{minimal}, {extra}")).is_err(), "{extra}");
    }
    for tag in ["successor", "register-auto", "metadata-update-ref"] {
        assert!(
            parse(&minimal.replace("action: register", &format!("action: {tag}")))
                .unwrap_err()
                .contains("unknown public action")
        );
    }
}

struct Plans {
    calls: Vec<&'static str>,
    replayed: bool,
    input: Option<std::path::PathBuf>,
}

impl Plans {
    fn plan(&self, source: Option<&Source>) -> Value {
        // Deliberately carry a private field to detect accidental publication.
        let sha = source.map_or_else(|| "a".repeat(64), |s| s.sha256.clone());
        json!({"planDigest":sha,"summary":{"fileDigest":sha},"replayed":self.replayed,"private":"never-print"})
    }
}

impl WriteAdapter for Plans {
    type Plan = Value;
    fn library_id(&self) -> &str {
        "demo"
    }
    fn capability(&self, _: &Operation) -> Result<(), String> {
        Ok(())
    }
    fn preview(&mut self, _: &Operation, source: Option<&Source>) -> Result<Value, PrepareError> {
        self.calls.push("preview");
        Ok(self.plan(source))
    }
    fn prepare(&mut self, _: &Operation, source: Option<&Source>) -> Result<Value, PrepareError> {
        self.calls.push("prepare");
        if let Some(source) = source {
            assert_eq!(source.path.file_name().unwrap(), "input.dat");
            use sha2::{Digest, Sha256};
            let bytes = fs::read(&source.path).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(bytes)), source.sha256);
            assert_ne!(
                fs::canonicalize(&source.path).unwrap(),
                fs::canonicalize(self.input.as_ref().unwrap()).unwrap(),
                "commit must not receive the caller's mutable input path"
            );
        }
        Ok(self.plan(source))
    }
    fn preview_fields<'a>(&self, plan: &'a Value) -> Result<(&'a str, bool, Value), String> {
        Ok((
            plan["planDigest"].as_str().ok_or("missing digest")?,
            plan["replayed"].as_bool().ok_or("missing replay status")?,
            plan["summary"].clone(),
        ))
    }
    fn commit(&mut self, _: &Operation, _: &Value) -> Result<(), CommitError> {
        self.calls.push("commit");
        Ok(())
    }
    fn read_back(&mut self, _: &Operation, _: &Value) -> Observation {
        self.calls.push("observe");
        Observation {
            status: ItemStatus::Applied,
            reason: None,
            evidence: Some(json!({"verified":true})),
        }
    }
}

#[test]
fn file_backed_plans_preview_without_commit_and_check_approved_digest_before_apply() {
    let f = Fixture::new();
    let path = f._dir.path().join("input.dat");
    fs::write(&path, b"original").unwrap();
    for op in [
        "action: register, request_id: k, source: input.dat, target_id: auto, title: first",
        "action: register, request_id: k, source: input.dat, successor_of: '42@v1', replace_member: left",
    ] {
        let req = parse(op).unwrap();
        let mut adapter = Plans {
            calls: vec![],
            replayed: false,
            input: Some(path.clone()),
        };
        let plan = preview(&req, &f.request_file, &f.target, &mut adapter).unwrap();
        assert_eq!(adapter.calls, ["preview"]);
        let digest = plan["planDigest"].as_str().unwrap();
        assert_eq!(plan["summary"]["fileDigest"], digest);
        assert_eq!(
            to_value(req.preview(&f.request_file).unwrap()).unwrap()["operations"][0]["sha256"],
            digest
        );
        assert!(!plan.to_string().contains("never-print"));
        let stale = "0".repeat(64);
        let apply = |a: &mut Plans, d: &str| {
            apply_checked(&req, &f.request_file, &f.target, a, Some(d)).unwrap()
        };
        assert!(!apply(&mut adapter, &stale).is_applied());
        assert_eq!(adapter.calls, ["preview", "prepare"]);
        assert!(apply(&mut adapter, digest).is_applied());
        assert_eq!(&adapter.calls[2..], ["prepare", "commit", "observe"]);
        adapter.replayed = true;
        assert!(!apply(&mut adapter, &stale).is_applied());
        assert_eq!(&adapter.calls[5..], ["prepare"]);
        assert!(apply(&mut adapter, digest).is_applied());
        assert_eq!(&adapter.calls[6..], ["prepare", "commit", "observe"]);
        adapter.replayed = false;
        fs::write(&path, b"replaced between preview and apply").unwrap();
        assert!(!apply(&mut adapter, digest).is_applied());
        assert_eq!(&adapter.calls[9..], ["prepare"]);
        fs::write(&path, b"original").unwrap();
    }
}

#[test]
fn keyed_registration_can_apply_without_an_approved_digest() {
    let f = Fixture::new();
    let path = f._dir.path().join("input.dat");
    fs::write(&path, b"original").unwrap();
    let req =
        parse("action: register, request_id: k, source: input.dat, target_id: auto, title: first")
            .unwrap();
    let mut adapter = Plans {
        calls: vec![],
        replayed: false,
        input: Some(path),
    };
    assert!(
        apply_checked(&req, &f.request_file, &f.target, &mut adapter, None)
            .unwrap()
            .is_applied()
    );
    assert_eq!(adapter.calls, ["prepare", "commit", "observe"]);
}

#[test]
fn unkeyed_correction_cannot_bypass_a_stale_digest_and_batches_cannot_write_a_prefix() {
    let f = Fixture::new();
    let exact = "action: metadata-update, ref: '42@v1', expected: {title: ok}, set: {title: ok}";
    let mut adapter = Plans {
        calls: vec![],
        replayed: true,
        input: None,
    };
    let req = parse(exact).unwrap();
    let stale = "b".repeat(64);
    assert!(
        !apply_checked(&req, &f.request_file, &f.target, &mut adapter, Some(&stale))
            .unwrap()
            .is_applied()
    );
    assert_eq!(adapter.calls, ["prepare"]);
    assert!(
        apply_checked(&req, &f.request_file, &f.target, &mut adapter, None)
            .unwrap()
            .is_applied()
    );
    for (op, reason) in [
        (exact, "exact metadata-update requires a single operation"),
        (
            "action: register, request_id: k, successor_of: '42@v1'",
            "batch request_id",
        ),
    ] {
        let yaml = format!(
            "library_id: demo\noperations:\n- {{action: relation-remove, id: old}}\n- {{{op}}}"
        );
        assert!(Request::parse(&yaml).unwrap_err().contains(reason));
    }
    let old = Request::parse(THREE).unwrap();
    assert!(apply_checked(&old, &f.request_file, &f.target, &mut adapter, Some(&stale)).is_err());
    assert!(preview(&old, &f.request_file, &f.target, &mut adapter).is_err());
    assert_eq!(adapter.calls, ["prepare", "prepare", "commit", "observe"]);
}
