//! Isolated Web API state and checked original. No plugin or HTTP server is started.
use super::*;
use crate::resource_records::eagle::service::{CardIdentity, CardView};

mod name;

struct Card {
    f: Fixture,
    index: PathBuf,
    identity: CardIdentity,
    original: PathBuf,
}

impl Card {
    fn new() -> Self {
        let f = Fixture::writable_fixed(json!([]));
        let library = f.probe.borrow().path.clone();
        let original = library.join("42.media");
        let index = library.join("index.json");
        fs::write(&original, b"unchanged image").unwrap();
        let identity = CardIdentity {
            item_id: "CARD".into(),
            origin_ref: "42@v1".into(),
            key: "fixture-key".into(),
            sha256: sha(b"unchanged image"),
            filename: Some("42.png".into()),
        };
        let note = json!({"format":OBJECT_TAG,"libraryId":"fixture","ref":"42@v1","key":"fixture-key",
            "filename":"42.png","sha256":identity.sha256,"requestHash":"e".repeat(64)});
        let item = json!({"id":"CARD","name":"42","isDeleted":false,"annotation":note.to_string(),
            "tags":[OBJECT_TAG,format!("rr-registration-{}",sha(b"fixture-key")),"keep"],
            "star":4,"folders":["personal"],"filePath":original});
        f.probe.borrow_mut().items.push(item);
        Self {
            f,
            index,
            identity,
            original,
        }
    }

    fn writer(&self) -> Eagle {
        self.f.reopen_fixed()
    }
    fn item(&self) -> Value {
        self.f.probe.borrow().items[1].clone()
    }
    fn plan(&self) -> Value {
        self.writer()
            .preflight_card(&self.identity, None, &view())
            .unwrap()
    }
    fn publish(&self, plan: &Value) {
        let binding = json!({"objectId":"CARD","originRef":"42@v1","registrationKey":"fixture-key",
            "sha256":self.identity.sha256,"filename":self.identity.filename,"ref":"42@v1"});
        let mut reused = binding.clone();
        reused["ref"] = json!("73@v2");
        let rows = view().versions;
        let payload = json!({"itemId":"FIXED","parent":null,"seedTag":null,"manifest":{
            "schemaVersion":2,"libraryId":"fixture","relations":[],"idHighWater":73,"receipts":{},
            "currentByLineage":{"42":"73@v2"},
            "resources":[{"id":"42","lineageId":"42","versions":[{"id":"v1","parent":null,
                "snapshot":rows[0]["snapshot"],"file":binding}]},
                {"id":"73","lineageId":"42","versions":[{"id":"v2","parent":"42@v1",
                "snapshot":rows[1]["snapshot"],"file":reused}]}],"cardPlans":{"CARD":plan}
        }})
        .to_string();
        fs::write(&self.index,format!(r#"{{"format":"resource-records-fixed-index-v1","sha256":"{}","payload":{payload}}}"#,sha(payload.as_bytes()))).unwrap();
    }
}

fn view() -> CardView {
    let rows = [("42@v1","旧名",false),("73@v2","新名",true)].map(|(r,title,current)|
        json!({"ref":r,"snapshot":{"title":title,"tags":[],"collections":[],"uses":[],"body":"资料"},"current":current}));
    CardView {
        title: "新名".into(),
        versions: rows.into(),
    }
}
