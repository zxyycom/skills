use super::*;
use crate::resource_records::projection::{Object, ProjectedRecord, ProjectedVersion};

#[test]
fn downstream_main_is_exact_while_bare_version_includes_sibling_member_users() {
    let snapshot = pack_with_separate_main_and_mask();
    for (input, anchor, include_members, expected) in [
        ("R@v1#main", "R@v1/main", false, json!(["P@v1/base-second"])),
        ("R@v1/mask", "R@v1/mask", false, json!(["P@v1/mask-first"])),
        ("R@v1", "R@v1", false, json!(["P@v1/whole"])),
        (
            "R@v1",
            "R@v1",
            true,
            json!(["P@v1/whole", "P@v1/mask-first", "P@v1/base-second"]),
        ),
    ] {
        let args = Args {
            positionals: vec![input.into()],
            direction: Some("downstream".into()),
            types: vec!["member".into()],
            include_members,
            ..Default::default()
        };
        let result = run(&args, &snapshot).unwrap();
        let users: Vec<_> = result["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edge| edge["from"].as_str().unwrap())
            .collect();
        assert_eq!(json!(users), expected, "{input}: {result}");
        assert_eq!(result["anchor"], anchor, "{input}: {result}");
        assert_eq!(result["resolvedAnchor"], anchor, "{input}: {result}");
    }
}

fn pack_with_separate_main_and_mask() -> Snapshot {
    let aliases = [
        ("mask-first", "R@v1/mask"),
        ("base-second", "R@v1/main"),
        ("whole", "R@v1"),
    ];
    let pack = record(
        "P",
        None,
        aliases
            .iter()
            .map(|&(id, target)| ProjectedMember {
                id: id.into(),
                target: MemberTarget::Alias {
                    reference: target.into(),
                    sha256: None,
                    role: None,
                },
            })
            .collect(),
    );
    let original = record(
        "R",
        Some(object("base")),
        vec![ProjectedMember {
            id: "mask".into(),
            target: MemberTarget::Object(object("mask")),
        }],
    );
    let edges = aliases
        .into_iter()
        .map(|(id, target)| Edge {
            id: None,
            from: format!("P@v1/{id}"),
            to: Some(target.into()),
            kind: "member".into(),
            role: None,
            order: None,
            evidence: None,
            terminal: None,
        })
        .collect();
    Snapshot {
        library_id: "fixture".into(),
        revision: "current".into(),
        records: vec![original, pack],
        edges,
        version_index: Default::default(),
    }
}

fn object(locator: &str) -> Object {
    Object {
        locator: locator.into(),
        sha256: "1".repeat(64),
        filename: None,
    }
}

fn record(id: &str, file: Option<Object>, members: Vec<ProjectedMember>) -> ProjectedRecord {
    ProjectedRecord {
        id: id.into(),
        title: None,
        indexed_body: None,
        kind: RecordKind::Resource,
        tags: Vec::new(),
        collections: Vec::new(),
        uses: Vec::new(),
        versions: vec![ProjectedVersion {
            id: "v1".into(),
            file,
            primary_member_id: None,
            members,
        }],
    }
}
