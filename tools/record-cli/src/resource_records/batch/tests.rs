use super::*;
use serde_json::{Value, json, to_value};
use std::fs;
mod fixture;
mod planned;
mod registration;
mod wire_contract;
use fixture::{Adapter, Fixture};

const THREE: &str = "library_id: demo\noperations:\n  - {action: relation-remove, id: one}\n  - {action: relation-remove, id: two}\n  - {action: relation-remove, id: three}\n";

#[test]
fn static_validation_rejects_invalid_contract_before_opening_sources() {
    for (ops, reason) in [
        (
            "- {action: relation-update, id: x, to: A@v1}\n- {action: register, ref: A@v1, source: absent}",
            "forward reference",
        ),
        (
            "- {action: pack-create, ref: P@v1, members: [{id: x, target: A@v1}]}\n- {action: relation-add, id: e, from: P@v1#wrong, to: B@v1, type: reference}",
            "unknown pack member",
        ),
        (
            "- {action: relation-add, id: one, from: A@v1#main, to: B@v1, type: input, role: base, order: 1}\n- {action: relation-add, id: two, from: A@v1/main, to: C@v1, type: input, role: other, order: 1}",
            "conflicting input order",
        ),
    ] {
        let input = format!(
            "library_id: demo\noperations:\n  {}\n",
            ops.replace('\n', "\n  ")
        );
        let error = Request::parse(&input).unwrap_err();
        assert!(error.contains(reason), "{input}\n{error}");
    }
}

fn statuses(report: &Report) -> Vec<ItemStatus> {
    report
        .operations
        .iter()
        .map(|i| i.observation.status)
        .collect()
}

#[test]
fn precondition_failure_preserves_verified_earlier_result_and_stops_later_items() {
    let fixture = Fixture::new();
    let mut unknown = Adapter {
        unknown_prepare: Some("two"),
        ..Default::default()
    };
    let result = fixture.apply(THREE, &mut unknown);
    assert_eq!(
        statuses(&result),
        [
            ItemStatus::Applied,
            ItemStatus::Unknown,
            ItemStatus::NotExecuted
        ]
    );
    assert_eq!(unknown.prepared, ["one", "two"]);
    assert_eq!(unknown.committed, ["one"]);
    assert_eq!(unknown.observed, ["one"]);
}
