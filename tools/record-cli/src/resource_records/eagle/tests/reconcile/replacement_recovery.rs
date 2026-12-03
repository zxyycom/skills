use super::*;

#[test]
fn rejected_index_stops_batch_and_reuses_import_after_recovery() {
    let f = Fixture::new();
    let (index, first) = rejected_registration(&f, REGISTER);
    assert_eq!(first["operations"][1]["status"], "not-executed");
    assert_eq!(
        first["operations"][0]["evidence"]["unpublishedObjectIds"],
        json!(["CREATED-1"])
    );
    assert!(f.reopen_fixed().current().unwrap().record("R").is_err());
    assert_eq!(f.probe.borrow().adds, 1);
    let before = fs::read(&index).unwrap();
    let report = apply(&f, &mut f.reopen_fixed(), REGISTER);
    assert_eq!(report["status"], "applied", "{report}");
    assert_ne!(fs::read(index).unwrap(), before);
    assert_eq!(f.probe.borrow().adds, 1);
    let read = f.reopen_fixed().current().unwrap();
    assert_eq!(read.record("R").unwrap().tags, ["original"]);
    assert_eq!(read.edges.len(), 1);
}
