use super::*;

#[test]
fn decision_metadata_search_uses_only_published_segments_and_relation_summaries() {
    use record_cli::queries::{
        matcher::MatchMode,
        options::{SearchOptions, SearchScope},
    };
    let old = json!({"name":"old","sourcePath":"archive/260101-old.md","title":"Old title","status":"archived","alignment":"aligned","createdAt":"2026-01-01T00:00:00Z","purpose":"Purpose","background":"Background","decision":"Choice","tags":["topic"],"relations":[]});
    let current = json!({"name":"new","sourcePath":"260102-new.md","title":"Ｒｅｄ title","status":"active","alignment":"aligned","createdAt":"2026-01-02T00:00:00Z","purpose":"Purpose","background":"Background","decision":"Choice","tags":["blue"],"relations":[{"type":"修订","target":"260101-old","summary":"special reason"}]});
    let snapshot = QuerySnapshot::new(
        parse_index(
            &fixture("decisions", json!({"260101-old":old,"260102-new":current})),
            &decision::Definition,
        )
        .unwrap(),
    );
    let search = |text: &str, mode: MatchMode| {
        let opts = SearchOptions {
            text: text.into(),
            scope: SearchScope::Metadata,
            mode,
            tags: vec![],
            relation: RelationFilter {
                related_to: None,
                direction: None,
                relation_type: None,
            },
            limit: 20,
        };
        serde_json::to_value(
            dq::project_metadata(&snapshot, &opts, StatusFilter::All, AlignmentFilter::All)
                .unwrap(),
        )
        .unwrap()
    };
    let all = search("red blue", MatchMode::All);
    assert_eq!(all["records"][0]["decisionId"], "260102-new");
    assert_eq!(all["records"][0]["matchedFields"], json!(["title", "tags"]));
    assert!(all["records"][0].get("previews").is_none());
    assert!(
        search("red blue", MatchMode::Phrase)["records"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let relation = search("special reason", MatchMode::Phrase);
    assert_eq!(relation["records"].as_array().unwrap().len(), 1);
    assert_eq!(
        relation["records"][0]["matchedRelations"],
        json!([{"type":"修订","target":"260101-old","summary":"special reason"}])
    );
    assert!(
        search("修订", MatchMode::Phrase)["records"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let target_text = search("260101-old", MatchMode::Phrase);
    assert!(
        target_text["records"]
            .as_array()
            .unwrap()
            .iter()
            .all(|record| record["decisionId"] != "260102-new")
    );
}
