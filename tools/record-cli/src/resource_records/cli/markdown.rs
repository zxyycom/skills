use super::{
    ListPage, PageWindow,
    storage::{encode, load_index, load_index_graph, safe_dir, scan},
};
use crate::{
    resource_records::{
        graph,
        model::{self, Entry, Index, Location, Record},
        projection::{
            Edge, ExactRef, MemberTarget, Object, ProjectedMember, ProjectedRecord,
            ProjectedVersion, ReadAdapter, RecordKind, Snapshot,
        },
    },
    source::{self, RelativePath},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

pub(super) struct Markdown {
    root: source::Root,
    dir: String,
    id: String,
    index: Index,
    edges: Vec<graph::Edge>,
    revision: String,
}

impl Markdown {
    pub(super) fn open(path: &Path, dir: &str, id: Option<&str>) -> Result<Self, String> {
        let root = source::open_root(path).map_err(|e| e.to_string())?;
        let (index, edges) = load_index_graph(root.path(), dir)?;
        let revision = format!("sha256:{:x}", Sha256::digest(encode(&index)?));
        let id = id.map(str::to_owned).unwrap_or_else(|| {
            let location = root.path().join(dir);
            format!(
                "markdown-{:x}",
                Sha256::digest(location.as_os_str().as_encoded_bytes())
            )
        });
        Ok(Self {
            root,
            dir: dir.into(),
            id,
            index,
            edges,
            revision,
        })
    }

    pub(super) fn records_dir(&self) -> Result<PathBuf, String> {
        safe_dir(self.root.path(), &self.dir)
    }

    fn entry(&self, id: &str) -> Result<&Entry, String> {
        self.index
            .records
            .binary_search_by(|e| e.record.id().cmp(id))
            .map(|i| &self.index.records[i])
            .map_err(|_| format!("record not found: {id}"))
    }

    fn read_card(&self, id: &str) -> Result<(Record, String, String, &Entry), String> {
        let entry = self.entry(id)?;
        let mut text = String::new();
        self.open_file(&entry.source_path)?
            .read_to_string(&mut text)
            .map_err(|e| format!("{}: {e}", entry.source_path))?;
        let (record, body) = model::parse(&text)?;
        if record.id() != id {
            return Err(format!(
                "{}: current source ID does not match index",
                entry.source_path
            ));
        }
        Ok((record, body, model::fingerprint(&text), entry))
    }

    fn open_file(&self, path: &str) -> Result<File, String> {
        let relative = RelativePath::new(path).map_err(|e| e.to_string())?;
        source::open_resource_file(&self.root, &relative).map_err(|e| format!("{path}: {e}"))
    }

    pub(super) fn render_page(
        &self,
        ids: &[&str],
        window: PageWindow,
        view: super::args::ListView,
    ) -> Result<String, String> {
        let records = ids
            .iter()
            .map(|id| self.entry(id))
            .collect::<Result<_, _>>()?;
        let page = ListPage {
            records,
            total: window.total,
            offset: window.offset,
            limit: window.limit,
            freshness: "unchecked",
        };
        super::render::list(&page, &self.index, view)
    }

    pub(super) fn attach_selection(
        value: &mut Value,
        reference: ExactRef<'_>,
    ) -> Result<(), String> {
        let versions = value["record"]["versions"]
            .as_array()
            .ok_or("collection has no versions")?;
        let version = versions
            .iter()
            .find(|version| version["id"] == reference.version)
            .ok_or("version not found in current source")?;
        value["selected"] = if let Some(id) = reference.member {
            if let Some(file) = find_member(version, "files", id) {
                json!({"file":file})
            } else if let Some(member) = find_member(version, "members", id) {
                json!({"member":member})
            } else if id == "main"
                && let Some(files) = version["files"].as_array()
                && files.len() == 1
                && version["members"].as_array().is_some_and(Vec::is_empty)
            {
                json!({"file":files[0]})
            } else {
                return Err("member not found in current source".into());
            }
        } else {
            json!({"version":version})
        };
        Ok(())
    }
}

fn find_member<'a>(version: &'a Value, field: &str, id: &str) -> Option<&'a Value> {
    version[field]
        .as_array()?
        .iter()
        .find(|item| item["id"] == id)
}

impl ReadAdapter for Markdown {
    fn current(&self) -> Result<Snapshot, String> {
        let edges = self
            .edges
            .iter()
            .map(|edge| Edge {
                id: None,
                from: normalize_edge_ref(&edge.from),
                to: edge.to.as_deref().map(normalize_edge_ref),
                kind: edge.kind.clone(),
                role: None,
                order: edge.evidence.as_ref().and_then(|e| e["order"].as_u64()),
                evidence: edge.evidence.clone(),
                terminal: edge.terminal.clone(),
            })
            .collect();
        Ok(Snapshot {
            library_id: self.id.clone(),
            revision: self.revision.clone(),
            records: self
                .index
                .records
                .iter()
                .map(|e| project(&e.record))
                .collect(),
            edges,
            version_index: Default::default(),
        })
    }

    fn detail(&self, _: &Snapshot, id: &str) -> Result<Value, String> {
        let (record, body, digest, entry) = self.read_card(id)?;
        Ok(json!({
            "record":record, "body":body, "selected":{}, "sourcePath":entry.source_path,
            "sourceRevision":digest, "indexedSourceRevision":entry.source_revision,
            "freshness":if digest == entry.source_revision {"current"} else {"stale"},
        }))
    }

    fn verify_fetch(&self, _: &Snapshot, id: &str) -> Result<(), String> {
        let (_, _, digest, entry) = self.read_card(id)?;
        if digest != entry.source_revision {
            return Err(format!(
                "{}: source revision is stale; verify with maintenance check-index",
                entry.source_path
            ));
        }
        Ok(())
    }

    fn open_object(&self, _: &Snapshot, object: &Object) -> Result<Box<dyn Read>, String> {
        self.open_file(&object.locator)
            .map(|file| Box::new(file) as Box<dyn Read>)
    }

    fn indexed_matches(&self, id: &str, query: &str) -> Result<Vec<String>, String> {
        let record = serde_json::to_value(&self.entry(id)?.record).map_err(|e| e.to_string())?;
        let mut fields = Vec::new();
        match_fields(&record, "record", query, &mut fields);
        Ok(fields)
    }
}

fn match_fields(value: &Value, path: &str, query: &str, hits: &mut Vec<String>) {
    match value {
        Value::String(s) if s.to_lowercase().contains(query) => hits.push(path.into()),
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                match_fields(item, &format!("{path}[{i}]"), query, hits);
            }
        }
        Value::Object(fields) => {
            for (name, item) in fields {
                match_fields(item, &format!("{path}.{name}"), query, hits);
            }
        }
        _ => {}
    }
}

fn project(record: &Record) -> ProjectedRecord {
    match record {
        Record::Collection {
            id,
            title,
            parent,
            tags,
            selections,
            ..
        } => ProjectedRecord {
            id: id.clone(),
            title: Some(title.clone()),
            indexed_body: None,
            kind: RecordKind::Collection,
            tags: tags.clone(),
            collections: parent.iter().cloned().collect(),
            uses: selections.iter().map(|s| s.slot.clone()).collect(),
            versions: Vec::new(),
        },
        Record::Resource {
            id,
            title,
            collection,
            tags,
            versions,
            ..
        } => ProjectedRecord {
            id: id.clone(),
            title: Some(title.clone()),
            indexed_body: None,
            kind: RecordKind::Resource,
            tags: tags.clone(),
            collections: vec![collection.clone()],
            uses: Vec::new(),
            versions: versions.iter().map(project_version).collect(),
        },
    }
}

fn project_version(version: &model::Version) -> ProjectedVersion {
    let mut members: Vec<_> = version
        .files
        .iter()
        .map(|file| ProjectedMember {
            id: file.id.clone(),
            target: MemberTarget::Object(project_file(file)),
        })
        .collect();
    members.extend(version.members.iter().map(|member| ProjectedMember {
        id: member.id.clone(),
        target: MemberTarget::Alias {
            reference: normalize_edge_ref(&graph::key(&member.target)),
            sha256: None,
            role: None,
        },
    }));
    let sole_file =
        (version.files.len() == 1 && version.members.is_empty()).then(|| &version.files[0]);
    ProjectedVersion {
        id: version.id.clone(),
        file: sole_file.map(project_file),
        primary_member_id: sole_file.map(|file| file.id.clone()),
        members,
    }
}

fn project_file(file: &model::File) -> Object {
    let mut local = file.locations.iter().filter_map(|loc| match loc {
        Location::Workspace { path } => Some(path.as_str()),
        _ => None,
    });
    let first = local.next();
    // Several candidate paths do not prove which is authoritative. Never fall back to an external location.
    let locator = first.filter(|_| local.next().is_none()).unwrap_or_default();
    let name_path = first.or_else(|| {
        file.locations.first().map(|loc| match loc {
            Location::Workspace { path } | Location::External { path, .. } => path.as_str(),
        })
    });
    Object {
        locator: locator.into(),
        sha256: file
            .sha256
            .as_deref()
            .unwrap_or_default()
            .trim_start_matches("sha256:")
            .into(),
        filename: name_path
            .and_then(|p| p.rsplit(['/', '\\']).next())
            .map(str::to_owned),
    }
}

fn normalize_edge_ref(reference: &str) -> String {
    reference.replace('#', "/")
}

pub(super) fn check(root: &Path, dir: &str) -> Result<Value, String> {
    let (current, _) = scan(root, dir)?;
    let idx = load_index(root, dir)?;
    if encode(&current)? != encode(&idx)? {
        return Err("index stale; review and authorize maintenance rebuild-index --apply".into());
    }
    Ok(json!({"valid":true,"count":current.records.len(),"freshness":"current"}))
}
