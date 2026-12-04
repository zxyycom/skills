use super::*;

fn edge(target: &str, summary: Option<&str>) -> Relation<u8> {
    Relation {
        summary_selector: None,
        kind: 1,
        target: target.into(),
        summary: summary.map(str::to_owned),
    }
}
fn source(id: &str, candidate: bool) -> SelectedSource<u8> {
    SelectedSource {
        id: id.into(),
        candidate,
        before: vec![edge("previous", Some("old"))],
    }
}

#[test]
fn groups_replace_completely_but_unmentioned_source_is_preserved() {
    let selected = vec![source("a", false), source("b", true)];
    let replacement = Replacement::Groups(vec![RelationGroup {
        source: "a".into(),
        relations: vec![edge("new", None)],
    }]);
    let planned = plan_relations(&selected, &replacement).unwrap();
    assert_eq!(planned[0].action, ReviewAction::Replace);
    assert_eq!(planned[0].after, vec![edge("new", None)]);
    assert!(
        planned[0]
            .after
            .iter()
            .all(|edge| edge.target != "previous")
    );
    assert_eq!(planned[1].action, ReviewAction::Establish);
    assert_eq!(planned[1].before, planned[1].after);
}

#[test]
fn clear_is_not_preserve_and_unchanged_is_reported() {
    let selected = vec![
        source("a", false),
        SelectedSource {
            id: "b".into(),
            candidate: false,
            before: vec![],
        },
    ];
    let planned = plan_relations(&selected, &Replacement::All(vec![])).unwrap();
    assert_eq!(planned[0].action, ReviewAction::Replace);
    assert!(planned[0].after.is_empty());
    assert_eq!(planned[1].action, ReviewAction::Unchanged);
}
