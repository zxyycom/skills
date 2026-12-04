use super::*;
mod body;
mod native;
use crate::resource_records::eagle::sha;
use std::{cell::Cell, fs, path::PathBuf};

struct Fixture {
    _root: tempfile::TempDir,
    index: LocalIndex,
    request: PathBuf,
}

impl Fixture {
    fn new(high: u64) -> Self {
        let root = tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap();
        let index = LocalIndex::bind(
            &root.path().join("absent.library"),
            "demo",
            &root.path().join("main.json"),
        )
        .unwrap();
        index.edit().unwrap().write(&json!({"schemaVersion":2,"libraryId":"demo","idHighWater":high,"resources":[],"relations":[],"receipts":{},"currentByLineage":{}})).unwrap();
        let request = root.path().join("request.yaml");
        fs::write(root.path().join("asset.bin"), b"media").unwrap();
        Self {
            _root: root,
            index,
            request,
        }
    }

    fn auto(&self, key: &str, guard: &str) -> Request {
        Request::parse_eagle(&format!("library_id: demo\n{guard}operations:\n- {{action: register, target_id: auto, request_id: {key}, title: Original, source: asset.bin}}\n"), &self.request, Some(self.index.library_path())).unwrap()
    }

    fn run(&self, request: &Request, media: &impl Media) -> Value {
        serde_json::to_value(apply(&self.index, request, &self.request, None, media).unwrap())
            .unwrap()
    }
}

type Discovery<'a> = dyn Fn(&Registration, bool) -> Result<Option<String>, String> + 'a;
type Import<'a> = dyn Fn(&Registration) -> Result<String, AddError> + 'a;

struct MediaFixture<'a> {
    discover: &'a Discovery<'a>,
    import: &'a Import<'a>,
}

impl Media for MediaFixture<'_> {
    fn discover(&self, reg: &Registration, pending: bool) -> Result<Option<String>, String> {
        (self.discover)(reg, pending)
    }
    fn import(&self, reg: &Registration) -> Result<String, AddError> {
        (self.import)(reg)
    }
    fn verify(&self, _: &[(String, String)]) -> Result<(), String> {
        panic!("unexpected media verification")
    }
    fn verify_confirmed(&self, id: &str, reg: &Registration) -> Result<(), String> {
        assert_eq!((self.discover)(reg, true)?.as_deref(), Some(id));
        Ok(())
    }
    fn verify_existing(&self, _: &plan::IndexedRegistration) -> Result<(), String> {
        panic!("unexpected verification of existing registration")
    }
}

#[test]
fn reserved_registration_tag_stops_local_batch_before_claim_or_media() {
    let f = Fixture::new(10);
    let before = f.index.require().unwrap().bytes;
    let request = Request::parse_eagle(
        "library_id: demo\noperations:\n- {action: register, target_id: auto, request_id: foreign-tag, title: Valid, source: asset.bin, tags: [RR-REGISTRATION-another-key]}\n",
        &f.request,
        Some(f.index.library_path()),
    )
    .unwrap();
    let report = apply_local(&f.index, &request, &f.request, None, || {
        panic!("a user-supplied registration tag reached media")
    })
    .unwrap();
    let output = serde_json::to_value(report).unwrap();
    assert_eq!(output["operations"][0]["status"], "not-applied");
    assert!(
        output["reason"]
            .as_str()
            .unwrap()
            .contains("reserved storage tag")
    );
    assert_eq!(f.index.require().unwrap().bytes, before);
    assert!(!f.index.edit().unwrap().has_unsettled_imports(None).unwrap());
}

#[test]
fn local_relation_edits_cannot_remove_or_rewrite_a_registered_parent() {
    let f = Fixture::new(10);
    let manifest = json!({"schemaVersion":2,"libraryId":"demo","idHighWater":10,
    "resources":[{"id":"A","title":"A","lineageId":"A","versions":[
        {"id":"v1","parent":null,"snapshot":{"title":"A","tags":[],"collections":[],"uses":[],"body":""}},
        {"id":"v2","parent":"A@v1","snapshot":{"title":"B","tags":[],"collections":[],"uses":[],"body":""}},
        {"id":"v3","parent":null,"snapshotBasis":"legacy-record","snapshot":{"title":"C","tags":[],"collections":[],"uses":[],"body":""}}
    ]}],"currentByLineage":{"A":"A@v3"},"receipts":{},"relations":[
        {"id":"history","type":"version-parent","from":"A@v3","to":"A@v2"}
    ]});
    f.index.edit().unwrap().write(&manifest).unwrap();
    let before = f.index.require().unwrap().bytes;
    for edit in [
        "action: relation-remove, id: history",
        "action: relation-update, id: history, to: 'A@v1'",
    ] {
        let request =
            Request::parse(&format!("library_id: demo\noperations: [{{{edit}}}]\n")).unwrap();
        let report = apply_local(&f.index, &request, &f.request, None, || {
            panic!("a relation edit reached media")
        })
        .unwrap();
        let output = serde_json::to_value(report).unwrap();
        assert_eq!(output["operations"][0]["status"], "not-applied");
        assert!(
            output["reason"]
                .as_str()
                .unwrap()
                .contains("parent is immutable")
        );
        assert_eq!(f.index.require().unwrap().bytes, before);
    }
}

#[test]
fn concurrent_auto_claims_exclude_same_key_but_replan_after_another_author() {
    let fixture = Fixture::new(10);
    let first = fixture.auto("first", "");
    let second = fixture.auto("second", "");
    let second_media = MediaFixture {
        discover: &|_, _| Ok(None),
        import: &|_| Ok("NativeSecond".into()),
    };
    let first_media = MediaFixture {
        discover: &|_, _| Ok(None),
        import: &|reg| {
            assert!(
                fixture
                    .index
                    .edit()
                    .unwrap()
                    .has_unsettled_imports(None)
                    .unwrap()
            );
            assert_eq!(reg.reference, "11@v1");
            let busy = fixture.run(
                &first,
                &MediaFixture {
                    discover: &|_, _| panic!("same key reached media"),
                    import: &|_| panic!("duplicate import"),
                },
            );
            assert!(
                busy["reason"]
                    .as_str()
                    .unwrap()
                    .contains("IMPORT_IN_PROGRESS")
            );
            let competing = fixture.run(&second, &second_media);
            assert_eq!(
                competing["operations"][0]["evidence"]["result"]["ref"], "11@v1",
                "{competing}"
            );
            Ok("NativeFirst".into())
        },
    };
    let result = fixture.run(&first, &first_media);
    assert_eq!(
        result["operations"][0]["evidence"]["result"]["ref"], "12@v1",
        "{result}"
    );
    let lock = fixture.index.edit().unwrap();
    let local = lock.read().unwrap().unwrap();
    assert_eq!(local.manifest["idHighWater"], 12);
    assert_eq!(
        local.manifest["resources"][0]["versions"][0]["file"]["objectId"],
        "NativeSecond"
    );
    assert_eq!(
        local.manifest["resources"][1]["versions"][0]["file"]["objectId"],
        "NativeFirst"
    );
    assert_eq!(
        local.manifest["receipts"]["first"]["import"]["observedRef"],
        "11@v1"
    );
    assert_eq!(
        local.manifest["receipts"]["first"]["summary"]["ref"],
        "12@v1"
    );
    assert!(!lock.has_unsettled_imports(Some(&local)).unwrap());
    drop(lock);
    let replay = fixture.run(
        &first,
        &MediaFixture {
            discover: &|_, _| panic!("committed replay reached media"),
            import: &|_| panic!("duplicate import"),
        },
    );
    assert_eq!(replay["operations"][0]["evidence"]["replayed"], true);
    assert_eq!(
        replay["operations"][0]["evidence"]["originalVerified"],
        false
    );
}

#[test]
fn oversized_final_registration_blocks_the_whole_batch_before_media() {
    let f = Fixture::new(10);
    let before = f.index.require().unwrap().bytes;
    let body = format!("#\n{}", "💡".repeat(999));
    let yaml = format!(
        "library_id: demo\nrequest_id: two\noperations:\n- {{action: register, target_id: auto, title: Valid, source: asset.bin}}\n- {{action: register, target_id: auto, title: Oversize, source: asset.bin, body: {}}}\n",
        json!(body)
    );
    let request = Request::parse_eagle(&yaml, &f.request, Some(f.index.library_path())).unwrap();
    let report = f.run(
        &request,
        &MediaFixture {
            discover: &|_, _| panic!("oversize batch reached discovery"),
            import: &|_| panic!("oversize batch reached import"),
        },
    );
    assert_eq!(report["status"], "stopped");
    assert!(
        report["reason"]
            .as_str()
            .is_some_and(|s| s.contains("12@v1") && s.contains("1001") && s.contains("1000")),
        "{report}"
    );
    assert_eq!(f.index.require().unwrap().bytes, before);
    assert!(!f.index.edit().unwrap().has_unsettled_imports(None).unwrap());
}

#[test]
fn stale_root_guard_is_checked_before_and_after_verified_media() {
    let fixture = Fixture::new(0);
    let initial = fixture.index.require().unwrap();
    let guard = format!("expected_index_sha256: '{}'\n", sha(&initial.bytes));
    let request = fixture.auto("root-guard", &guard);
    let observed = fixture.run(
        &request,
        &MediaFixture {
            discover: &|_, _| Ok(None),
            import: &|_| {
                let lock = fixture.index.edit().unwrap();
                let mut changed = initial.bytes.clone();
                changed.push(b' '); // exact bytes changed, semantic manifest did not
                lock.write_bytes(changed).unwrap();
                Ok("NativeGuard".into())
            },
        },
    );
    assert_eq!(
        observed["operations"][0]["evidence"]["itemId"],
        "NativeGuard"
    );
    assert_eq!(
        observed["operations"][0]["evidence"]["importStatus"],
        "confirmed"
    );
    assert_eq!(
        observed["operations"][0]["evidence"]["localCommitted"],
        false
    );
    assert!(
        observed["reason"]
            .as_str()
            .unwrap()
            .contains("expected_index_sha256")
    );
    let mut edited = initial.bytes.clone();
    edited.push(b' ');
    assert_eq!(fixture.index.require().unwrap().bytes, edited);
    let stale = fixture.run(
        &request,
        &MediaFixture {
            discover: &|_, _| panic!("stale guard reached media"),
            import: &|_| panic!("stale guard invoked import"),
        },
    );
    assert!(
        stale["reason"]
            .as_str()
            .unwrap()
            .contains("expected_index_sha256")
    );
    assert_eq!(fixture.index.require().unwrap().bytes, edited);
}

#[test]
fn lost_import_response_reconciles_unique_key_without_reimport() {
    let fixture = Fixture::new(3);
    let request = fixture.auto("lost", "");
    let original_index = fixture.index.require().unwrap().bytes;
    let displaced = std::cell::RefCell::new(None);
    let before_add = fixture.run(
        &request,
        &MediaFixture {
            discover: &|reg, pending| {
                assert!(!pending);
                // The prepared receipt exists by discovery. Make its next write
                // fail without permission tricks or a race with another process.
                let key_hash = super::super::digest_value(&reg.key).unwrap();
                let receipt = fixture.index.sidecar(&format!("import-{key_hash}.json"));
                let backup = receipt.with_extension("saved-for-test");
                fs::rename(&receipt, &backup).unwrap();
                fs::create_dir(&receipt).unwrap();
                displaced.replace(Some((receipt, backup)));
                Ok(None)
            },
            import: &|_| panic!("Add passed a failed write-ahead guard"),
        },
    );
    assert_eq!(
        before_add["operations"][0]["status"], "not-applied",
        "{before_add}"
    );
    assert!(
        before_add["operations"][0]["evidence"]
            .get("importStatus")
            .is_none()
    );
    assert!(
        before_add["reason"]
            .as_str()
            .unwrap()
            .contains("file must be regular")
    );
    assert_eq!(fixture.index.require().unwrap().bytes, original_index);
    let (receipt, backup) = displaced.into_inner().expect("fault injected at discovery");
    fs::remove_dir(&receipt).unwrap();
    fs::rename(backup, receipt).unwrap();

    let attempts = Cell::new(0);
    let marker = std::cell::RefCell::new(String::new());
    let first = fixture.run(
        &request,
        &MediaFixture {
            discover: &|_, pending| {
                assert!(
                    !pending,
                    "the restored prepared receipt must allow the first Add"
                );
                Ok(None)
            },
            import: &|reg| {
                attempts.set(attempts.get() + 1);
                marker.replace(reg.key.clone());
                Err(AddError::Unknown(
                    "fixture lost response after import".into(),
                ))
            },
        },
    );
    assert_eq!(first["operations"][0]["status"], "unknown", "{first}");
    assert_eq!(first["operations"][0]["evidence"]["localCommitted"], false);
    let no_match = fixture.run(
        &request,
        &MediaFixture {
            discover: &|_, pending| {
                assert!(pending);
                Ok(None)
            },
            import: &|_| panic!("unknown import was replayed"),
        },
    );
    assert_eq!(no_match["operations"][0]["status"], "unknown", "{no_match}");
    let recovered = fixture.run(
        &request,
        &MediaFixture {
            discover: &|reg, pending| {
                assert!(pending);
                assert_eq!(reg.key, *marker.borrow());
                assert_eq!(reg.sha256, sha(b"media"));
                Ok(Some("NativeLost".into()))
            },
            import: &|_| panic!("uniquely verified import should be reused"),
        },
    );
    assert_eq!(
        recovered["operations"][0]["evidence"]["itemId"], "NativeLost",
        "{recovered}"
    );
    assert_eq!(attempts.get(), 1);
    assert_eq!(fixture.index.require().unwrap().manifest["idHighWater"], 4);
}

#[test]
fn known_high_water_rejects_offline_rollback_without_allocating() {
    let fixture = Fixture::new(2);
    let before = fixture.index.require().unwrap().bytes;
    fixture
        .index
        .edit()
        .unwrap()
        .record_seen_high_water(3)
        .unwrap();
    let stale = fixture.run(
        &fixture.auto("stale", ""),
        &MediaFixture {
            discover: &|_, _| panic!("rollback reached Eagle"),
            import: &|_| panic!("rollback imported"),
        },
    );
    assert!(
        stale["reason"]
            .as_str()
            .unwrap()
            .contains("ID_HIGH_WATER_ROLLBACK")
    );
    assert_eq!(fixture.index.require().unwrap().bytes, before);
}

#[test]
fn independent_imports_in_one_batch_commit_once_and_reject_changed_source() {
    let fixture = Fixture::new(10);
    let root = fixture.request.parent().unwrap();
    fs::write(root.join("other.bin"), b"other").unwrap();
    let yaml = "library_id: demo\nrequest_id: two\noperations:\n- {action: register, target_id: auto, title: Asset, source: asset.bin}\n- {action: register, target_id: auto, title: Other, source: other.bin}\n";
    let request = Request::parse_eagle(yaml, &fixture.request, None).unwrap();
    let before = fixture.index.require().unwrap().bytes;
    let keys = std::cell::RefCell::new(Vec::new());
    let result = fixture.run(
        &request,
        &MediaFixture {
            discover: &|_, _| Ok(None),
            import: &|reg| {
                assert_eq!(fixture.index.require().unwrap().bytes, before);
                let mut keys = keys.borrow_mut();
                keys.push(reg.key.clone());
                Ok(format!("Item{}", keys.len()))
            },
        },
    );
    assert_eq!(result["status"], "applied", "{result}");
    let keys = keys.into_inner();
    assert_ne!(keys[0], keys[1]);
    assert_eq!(
        result["operations"][0]["evidence"]["result"]["ref"],
        "11@v1"
    );
    assert_eq!(
        result["operations"][1]["evidence"]["result"]["ref"],
        "12@v1"
    );
    let saved = fixture.index.require().unwrap().bytes;
    fs::write(root.join("other.bin"), b"changed").unwrap();
    let forbidden = MediaFixture {
        discover: &|_, _| panic!("changed request reached media"),
        import: &|_| panic!("changed request imported"),
    };
    let conflict = fixture.run(&request, &forbidden);
    assert!(
        conflict["reason"]
            .as_str()
            .unwrap()
            .contains("REQUEST_CONFLICT")
    );
    assert_eq!(fixture.index.require().unwrap().bytes, saved);
    let pinned = yaml.replace(
        "source: other.bin",
        &format!("source: other.bin, expected_sha256: '{}'", sha(b"other")),
    );
    let pinned = Request::parse_eagle(&pinned, &fixture.request, None).unwrap();
    let error = apply(&fixture.index, &pinned, &fixture.request, None, &forbidden)
        .err()
        .unwrap();
    assert!(error.contains("expected_sha256 mismatch"), "{error}");
}
