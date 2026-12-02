use super::*;
fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).to_string()).collect()
}

#[test]
fn batch_flags_and_retained_command_arguments_are_strict() {
    for domain in [Domain::Decision, Domain::Investigation] {
        let parsed = parse_mutation(
            domain,
            &args(&["batch", "--request-file=example.yaml", "--preflight"]),
        )
        .unwrap();
        assert!(matches!(
            parsed.command,
            MutationCommand::Batch {
                mode: BatchMode::Preflight,
                ref request_file,
                ..
            } if request_file == "example.yaml"
        ));
        assert!(
            parse_mutation(
                domain,
                &args(&["batch", "--request-file", "a", "--apply", "--preflight"])
            )
            .is_err()
        );
        assert!(parse_mutation(domain, &args(&["sync-index", "--preflight=true"])).is_err());
    }
    assert!(
        parse_mutation(
            Domain::Decision,
            &args(&["mark-aligned", "id", "--root", "a", "--root", "b"])
        )
        .is_err()
    );
    assert!(parse_mutation(Domain::Investigation, &args(&["archive", "one"])).is_err());
}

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
fn request_decoder_rejects_invalid_relation_groups() {
    for sources in [
        "[]",
        "[{selector: one, relations: []}, {selector: one, relations: []}]",
        "[{selector: one}]",
        "[{selector: one, relations: [{type: 修订, target: old}, {type: 替代, target: old}]}]",
        "[{selector: one, relations: [{type: 补充, target: old}]}]",
    ] {
        let input = format!(
            "operations:\n  - {{action: mark-aligned, selector: first}}\n  - action: set-relations\n    sources: {sources}\n"
        );
        assert!(
            request::decode(Domain::Decision, &input).is_err(),
            "{sources}"
        );
    }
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

#[test]
fn evolve_rejects_deletion_confirmation_field_without_discard() {
    for field in ["delete_recorded: false", "delete_recorded: true"] {
        let request = format!(
            "operations: [{{action: evolve, successors: [{{selector: one, alignment: aligned}}], {field}}}]"
        );
        assert!(request::decode(Domain::Decision, &request).is_err());
    }
}

#[test]
fn investigation_rename_rejects_confirmations_for_both_identity_kinds() {
    let request = "operations: [{action: rename, selector: one, to: two, rename_recorded_report: true, rename_recorded_candidate: false}]";
    assert!(request::decode(Domain::Investigation, request).is_err());
}
