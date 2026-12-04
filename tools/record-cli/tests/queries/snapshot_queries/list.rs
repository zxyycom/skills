use super::*;

#[test]
fn decision_list_default_filter_and_facets_include_archived_records() {
    let state = |name: &str, path: &str, status: &str, created: &str| json!({"name":name,"sourcePath":path,"title":"A clear title","status":status,"alignment":"aligned","createdAt":created,"purpose":"A clear purpose","background":"Clear background","decision":"A clear decision","tags":["topic"],"relations":[]});
    let bytes = fixture(
        "decisions",
        json!({"260101-one":state("one","260101-one.md","active","2026-01-01T00:00:00Z"),"260202-two":state("two","archive/260202-two.md","archived","2026-02-02T00:00:00Z")}),
    );
    let snapshot = QuerySnapshot::new(parse_index(&bytes, &decision::Definition).unwrap());
    let opts = options();
    let result = dq::project_list(
        &snapshot,
        dq::ListProjection {
            options: &opts,
            status: StatusFilter::Active,
            alignment: AlignmentFilter::All,
            created_from: None,
            created_to: None,
        },
    )
    .unwrap();
    assert_eq!(result.total, 1);
    assert_eq!(result.records[0].decision_id, "260101-one");
    assert_eq!(result.facets.record_count, 2);
    assert_eq!(result.facets.statuses.archived, 1);
}
