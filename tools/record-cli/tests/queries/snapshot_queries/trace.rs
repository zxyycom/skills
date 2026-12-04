use super::*;

#[test]
fn decision_trace_blocks_full_reallocation_event() {
    use record_cli::queries::{options::TraceOptions, trace::RequestedDirection};
    let state = |name: &str, path: &str, status: &str, relations: Value| json!({"name":name,"sourcePath":path,"title":"A clear title","status":status,"alignment":"aligned","createdAt":"2026-01-01T00:00:00Z","purpose":"A clear purpose","background":"Clear background","decision":"A clear decision","tags":["topic"],"relations":relations});
    let bytes = fixture(
        "decisions",
        json!({
          "260101-old-a":state("old-a","archive/260101-old-a.md","archived",json!([])),
          "260101-old-b":state("old-b","archive/260101-old-b.md","archived",json!([])),
          "260201-new-a":state("new-a","260201-new-a.md","active",json!([{"type":"重划","target":"260101-old-a"},{"type":"重划","target":"260101-old-b"}])),
          "260201-new-b":state("new-b","260201-new-b.md","active",json!([{"type":"重划","target":"260101-old-b"}]))
        }),
    );
    let snapshot = QuerySnapshot::new(parse_index(&bytes, &decision::Definition).unwrap());
    let result = dq::project_trace(
        &snapshot,
        &TraceOptions {
            selector: "260201-new-a".into(),
            direction: RequestedDirection::Predecessors,
            depth: Some(5),
            max_records: 3,
        },
    )
    .unwrap();
    let json = serde_json::to_value(result).unwrap();
    assert_eq!(json["traceIds"], json!(["260201-new-a"]));
    assert_eq!(
        json["blockedEvent"],
        json!({"kind":"reallocation","recordIds":["260101-old-a","260101-old-b","260201-new-a","260201-new-b"],"requiredMaxRecords":4})
    );
}

#[test]
fn decision_merge_event_includes_ordinary_direct_neighbor_as_trace() {
    use record_cli::queries::{options::TraceOptions, trace::RequestedDirection};
    let state = |name: &str, archived: bool, relations: Value| json!({"name":name,"sourcePath":format!("{}260101-{name}.md", if archived { "archive/" } else { "" }),"title":"Title","status":if archived { "archived" } else { "active" },"alignment":"aligned","createdAt":"2026-01-01T00:00:00Z","purpose":"Purpose","background":"Background","decision":"Choice","tags":["topic"],"relations":relations});
    let bytes = fixture(
        "decisions",
        json!({
            "260101-p2":state("p2",true,json!([])),
            "260101-p1":state("p1",true,json!([{"type":"修订","target":"260101-p2"}])),
            "260101-merge":state("merge",false,json!([{"type":"归并","target":"260101-p1"},{"type":"归并","target":"260101-p2"}]))
        }),
    );
    let snapshot = QuerySnapshot::new(parse_index(&bytes, &decision::Definition).unwrap());
    let result = dq::project_trace(
        &snapshot,
        &TraceOptions {
            selector: "260101-p2".into(),
            direction: RequestedDirection::Successors,
            depth: Some(1),
            max_records: 3,
        },
    )
    .unwrap();
    let value = serde_json::to_value(result).unwrap();
    assert_eq!(
        value["traceIds"],
        json!(["260101-merge", "260101-p1", "260101-p2"])
    );
    assert_eq!(value["contextIds"], json!([]));
    assert!(value.get("blockedEvent").is_none());
}
