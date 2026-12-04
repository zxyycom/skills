use super::*;
#[test]
fn grouped_replacements_keep_edge_summaries_and_explicit_empty() {
    let input = "operations:\n  - action: set-relations\n    sources:\n      - selector: one\n        relations:\n          - {type: 补充, target: two, summary: 'first=second'}\n      - {selector: three, relations: []}\n";
    let mut items = request::decode(Domain::Investigation, input).unwrap();
    let MutationCommand::Investigation(InvestigationCommand::SetRelations { groups, preflight }) =
        items.remove(0).command
    else {
        panic!("wrong command")
    };
    assert!(!preflight);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].source, "one");
    assert_eq!(groups[0].relations.len(), 1);
    assert_eq!(
        groups[0].relations[0].kind,
        InvestigationRelationKind::Supplement
    );
    assert_eq!(groups[0].relations[0].target, "two");
    assert_eq!(
        groups[0].relations[0].summary.as_deref(),
        Some("first=second")
    );
    assert_eq!(groups[1].source, "three");
    assert!(groups[1].relations.is_empty());
}

#[test]
fn request_decoder_rejects_invalid_document_shape() {
    for input in [
        "operations: [{action: mark-aligned, selector: one, selector: two}]",
        "operations: [{action: rename, selector: one, to: 42}]",
        "operations: [{action: rename, selector: one, to: two, rename_recorded_decision: null}]",
        "operations: [{action: mark-aligned, selector: one}]\n---\noperations: []",
        "operations: [{action: mark-aligned, selector: one, unknown: true}]",
    ] {
        assert!(request::decode(Domain::Decision, input).is_err(), "{input}");
    }
}

#[test]
fn evolve_distinguishes_preserved_and_cleared_relations() {
    let input = "operations:\n  - action: evolve\n    successors:\n      - {selector: one, alignment: aligned}\n      - {selector: two, alignment: unaligned, relations: []}\n";
    let mut items = request::decode(Domain::Decision, input).unwrap();
    let MutationCommand::Decision(DecisionCommand::Evolve {
        successors,
        relations: DecisionRelationOverride::Groups(groups),
        ..
    }) = items.remove(0).command
    else {
        panic!("wrong command")
    };
    assert_eq!(successors.len(), 2);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].source, "two");
    assert!(groups[0].relations.is_empty());
}
