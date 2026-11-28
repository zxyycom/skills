use super::*;
use crate::resource_records::batch::ItemStatus;
use crate::resource_records::batch::{Request, Target, apply};
use std::fs;

const COLLECTION: &str = "---\nschemaVersion: 1\nkind: collection\nid: root\ntitle: Root\nselections:\n  - slot: approved\n    target: {resource: A, version: v1, member: main}\n    basis: user-confirmed\n    scope: shot\n    evidence: {path: records/review.md}\n---\nHand-written collection notes\n";
const CARD: &str = "---\r\nschemaVersion: 1\r\nkind: resource\r\nid: A\r\ntitle: 非文本改写\r\ncollection: root\r\n# above tags, preserve\r\ntags: [候选]   # keep this comment\r\nversions:\r\n  - id: v1\r\n    members: []\r\n    files:\r\n      - id: main\r\n        role: primary\r\n        sha256: null\r\n        locations: []\r\n        gap: fixture without binary\r\n        specs: {custom_extension: {tags: [untouched], notes: 'not normalized'}}\r\n---\r\n自定义正文  \n\r\n## 保留原换行\r\n```yaml\r\ntags: [do-not-edit]\r\n```";
const EDIT: &str = "library_id: demo\noperations:\n  - {action: metadata-update, id: A, expected: {tags: [候选]}, set: {tags: [留用]}}\n";

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    recovery: PathBuf,
}

impl Fixture {
    fn new(card: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("library");
        let recovery = dir.path().join("recover");
        let fixture = Self {
            _dir: dir,
            root,
            recovery,
        };
        fs::create_dir_all(fixture.root.join("resources/records")).unwrap();
        fs::create_dir(&fixture.recovery).unwrap();
        fs::write(fixture.card(), card).unwrap();
        fs::write(fixture.collection(), COLLECTION).unwrap();
        let (index, _) = storage::scan(&fixture.root, "resources").unwrap();
        fs::write(fixture.index(), storage::encode(&index).unwrap()).unwrap();
        fixture
    }

    fn card(&self) -> PathBuf {
        self.root.join("resources/records/a.md")
    }
    fn collection(&self) -> PathBuf {
        self.root.join("resources/records/root.md")
    }
    fn index(&self) -> PathBuf {
        self.root.join("resources/resource-index.json")
    }
    fn add_second(&self, card: &str) -> PathBuf {
        let path = self.root.join("resources/records/b.md");
        fs::write(&path, card.replacen("id: A", "id: B", 1)).unwrap();
        let (index, _) = storage::scan(&self.root, "resources").unwrap();
        fs::write(self.index(), storage::encode(&index).unwrap()).unwrap();
        path
    }
    fn adapter(&self) -> MarkdownWrite {
        MarkdownWrite::new(self.root.clone(), "resources".into(), "demo".into())
    }

    fn apply(&self, yaml: &str) -> Value {
        let result = apply(
            &Request::parse(yaml).unwrap(),
            &self.recovery.join("request.yaml"),
            &Target {
                library_id: "demo".into(),
                library_path: self.root.clone(),
                recovery_dir: self.recovery.clone(),
                adapter: "markdown".into(),
            },
            &mut self.adapter(),
        )
        .unwrap();
        serde_json::to_value(result).unwrap()
    }
}

#[test]
fn markdown_batch_preserves_card_bytes_outside_tags_and_project_selections() {
    let fixture = Fixture::new(CARD);
    let output = fixture.apply(EDIT);
    assert_eq!(output["status"], "applied", "{output}");
    let expected = CARD.replacen("tags: [候选]", "tags: [\"留用\"]", 1);
    assert_eq!(fs::read(fixture.card()).unwrap(), expected.as_bytes());
    assert_eq!(
        fs::read(fixture.collection()).unwrap(),
        COLLECTION.as_bytes()
    );
    let after = storage::load_index(&fixture.root, "resources").unwrap();
    assert_eq!(after.records[0].record.tags(), ["留用"]);
    assert_eq!(
        after.records[0].source_revision,
        model::fingerprint(&expected)
    );
    assert_eq!(
        serde_json::to_value(&after.records[1].record).unwrap()["selections"][0]["basis"],
        "user-confirmed"
    );
}

#[test]
fn markdown_simple_block_and_absent_tags_are_edited_without_normalizing_other_lines() {
    let simple = CARD.replace(
        "tags: [候选]   # keep this comment\r\n",
        "tags: # retain key comment\r\n  - 候选\r\n# retain following comment\r\n",
    );
    let output = tags::rewrite(&simple, &["留用".into()]).unwrap();
    assert_eq!(
        output,
        simple.replace(
            "tags: # retain key comment\r\n  - 候选\r\n",
            "tags: [\"留用\"] # retain key comment\r\n"
        )
    );
    let empty = CARD.replace("tags: [候选]   # keep this comment\r\n", "");
    let output = tags::rewrite(&empty, &["留用".into()]).unwrap();
    assert_eq!(
        output,
        empty.replacen(
            "\r\n---\r\n自定义正文",
            "\r\ntags: [\"留用\"]\r\n---\r\n自定义正文",
            1
        )
    );
}

#[test]
fn markdown_refuses_to_drop_inline_comments_from_a_block_tag_list() {
    let card = CARD.replace(
        "tags: [候选]   # keep this comment",
        "tags:\r\n  - 候选 # human justification",
    );
    let fixture = Fixture::new(&card);
    let index = fs::read(fixture.index()).unwrap();
    let output = fixture.apply(EDIT);
    assert_eq!(output["operations"][0]["status"], "not-applied");
    assert!(
        output["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("losslessly"),
        "{output}"
    );
    assert_eq!(fs::read(fixture.card()).unwrap(), card.as_bytes());
    assert_eq!(fs::read(fixture.index()).unwrap(), index);
}

#[test]
fn markdown_later_unrepresentable_relation_prevents_supported_tag_edit() {
    let fixture = Fixture::new(CARD);
    let before = fs::read(fixture.index()).unwrap();
    let output = fixture.apply(&format!(
        "{EDIT}  - {{action: relation-remove, id: exists-only-in-eagle}}\n"
    ));
    assert_eq!(output["operations"][0]["status"], "not-executed");
    assert_eq!(output["operations"][1]["status"], "not-applied");
    assert_eq!(fs::read(fixture.card()).unwrap(), CARD.as_bytes());
    assert_eq!(fs::read(fixture.index()).unwrap(), before);
    assert_eq!(fs::read_dir(&fixture.recovery).unwrap().count(), 0);
}

#[test]
fn markdown_later_title_change_blocks_supported_tag_edit() {
    let fixture = Fixture::new(CARD);
    let index = fs::read(fixture.index()).unwrap();
    let output = fixture.apply(&format!(
        "{EDIT}  - {{action: metadata-update, id: A, expected: {{title: 非文本改写}}, set: {{title: 新标题}}}}\n"
    ));
    assert_eq!(output["operations"][0]["status"], "not-executed");
    assert_eq!(output["operations"][1]["status"], "not-applied");
    assert_eq!(fs::read(fixture.card()).unwrap(), CARD.as_bytes());
    assert_eq!(fs::read(fixture.index()).unwrap(), index);
    assert_eq!(fs::read_dir(&fixture.recovery).unwrap().count(), 0);
}

#[test]
fn markdown_later_unwritable_layout_blocks_all_tag_changes() {
    let fixture = Fixture::new(CARD);
    let second = CARD.replace(
        "tags: [候选]   # keep this comment",
        "tags:\r\n  - 候选 # retain justification",
    );
    let path = fixture.add_second(&second);
    let before = fs::read(&path).unwrap();
    let index = fs::read(fixture.index()).unwrap();
    let output = fixture.apply(&format!("{EDIT}  - {{action: metadata-update, id: B, expected: {{tags: [候选]}}, set: {{tags: [留用]}}}}\n"));
    assert_eq!(output["operations"][0]["status"], "not-executed");
    assert_eq!(output["operations"][1]["status"], "not-applied");
    assert!(
        output["operations"][1]["reason"]
            .as_str()
            .unwrap()
            .contains("losslessly")
    );
    assert_eq!(fs::read(fixture.card()).unwrap(), CARD.as_bytes());
    assert_eq!(fs::read(path).unwrap(), before);
    assert_eq!(fs::read(fixture.index()).unwrap(), index);
    assert_eq!(fs::read_dir(&fixture.recovery).unwrap().count(), 0);
}

#[test]
fn markdown_later_stale_expected_tags_preserve_prior_change() {
    let fixture = Fixture::new(CARD);
    let second = fixture.add_second(CARD);
    let before = fs::read(&second).unwrap();
    let output = fixture.apply(&format!("{EDIT}  - {{action: metadata-update, id: B, expected: {{tags: [已作废]}}, set: {{tags: [留用]}}}}\n"));
    assert_eq!(output["operations"][0]["status"], "applied");
    assert_eq!(output["operations"][1]["status"], "not-applied");
    assert!(
        output["operations"][1]["reason"]
            .as_str()
            .unwrap()
            .contains("expected tags do not match")
    );
    assert_eq!(fs::read(second).unwrap(), before);
    let index = storage::load_index(&fixture.root, "resources").unwrap();
    assert_eq!(index.records[0].record.tags(), ["留用"]);
    assert_eq!(index.records[1].record.tags(), ["候选"]);
}

#[test]
fn markdown_readback_does_not_confuse_updated_card_with_published_index() {
    let fixture = Fixture::new(CARD);
    let before_index = fs::read(fixture.index()).unwrap();
    let request = Request::parse(EDIT).unwrap();
    let serialized = serde_json::to_value(request).unwrap();
    let operation: Operation = serde_json::from_value(serialized["operations"][0].clone()).unwrap();
    let plan = fixture.adapter().prepare(&operation, None).unwrap();
    // This represents a process stop after source publication, but before the
    // index replacement. Reopen both files through a different adapter.
    let new_card = CARD.replacen("tags: [候选]", "tags: [\"留用\"]", 1);
    fs::write(fixture.card(), &new_card).unwrap();
    let observation = fixture.adapter().read_back(&operation, &plan);
    assert_eq!(observation.status, ItemStatus::Unknown);
    let evidence = observation.evidence.unwrap();
    assert_eq!(evidence["cardMatchesAfter"], true);
    assert_eq!(evidence["indexMatchesAfter"], false);
    assert_eq!(fs::read(fixture.index()).unwrap(), before_index);
    let blocked = fixture.apply(EDIT);
    assert!(
        blocked["operations"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("stale"),
        "{blocked}"
    );
    assert_eq!(fs::read(fixture.card()).unwrap(), new_card.as_bytes());
}
