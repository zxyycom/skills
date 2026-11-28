mod filters;

use super::{Args, Output, PageWindow, markdown::Markdown};
use crate::resource_records::projection::{
    ExactRef, MemberTarget, Object, ProjectedMember, ProjectedRecord, ProjectedVersion,
    ReadAdapter, RecordKind, Snapshot,
};
use filters::Filters;
use serde::Serialize;
use serde_json::{Value, json};

pub(super) fn run(
    a: &Args,
    adapter: &dyn ReadAdapter,
    snapshot: &Snapshot,
    markdown: Option<&Markdown>,
) -> Result<Output, String> {
    if let Some(target) = a.positionals.first() {
        return detail(adapter, snapshot, target, markdown.is_some()).map(Output::Json);
    }
    let (page, window) = search_page(a, adapter, snapshot)?;
    if let (false, Some(view), Some(markdown)) = (a.json, a.view, markdown) {
        let ids: Vec<_> = page.iter().map(|item| item.record.id.as_str()).collect();
        return markdown.render_page(&ids, window, view).map(Output::Text);
    }
    Ok(Output::Json(page_json(
        &page,
        window,
        a.body,
        markdown.is_some(),
    )))
}

fn search_page<'a>(
    a: &Args,
    adapter: &dyn ReadAdapter,
    snapshot: &'a Snapshot,
) -> Result<(Vec<Candidate<'a>>, PageWindow), String> {
    let mut records: Vec<_> = snapshot.records.iter().collect();
    records.sort_by_key(|record| &record.id);
    let filters = Filters::new(a, snapshot);
    let query = a.query.as_ref().map(|s| s.to_lowercase());
    let mut page = Vec::new();
    let mut window = PageWindow {
        total: 0,
        offset: a.offset,
        limit: a.limit.unwrap_or(50),
    };
    for record in records {
        if !filters.matches(record) {
            continue;
        }
        let hits = matching_refs(a, adapter, snapshot, record, query.as_deref())?;
        if hits.is_empty() {
            continue;
        }
        if window.total >= window.offset && page.len() < window.limit {
            page.push(Candidate { record, hits });
        }
        window.total += 1;
    }
    Ok((page, window))
}

fn page_json(page: &[Candidate<'_>], window: PageWindow, body: bool, markdown: bool) -> Value {
    let records: Vec<_> = page.iter().map(|item| Brief::from(item.record)).collect();
    let hits: Vec<_> = page.iter().flat_map(|item| &item.hits).collect();
    json!({
        "records":records, "hits":hits, "total":window.total, "offset":window.offset, "limit":window.limit,
        "truncated":window.total > window.offset.saturating_add(page.len()),
        "coverage":if body {"index-and-markdown-body"} else {"index"},
        "freshness":if markdown {"unchecked"} else {"current-index"},
    })
}

fn detail(
    adapter: &dyn ReadAdapter,
    snapshot: &Snapshot,
    target: &str,
    markdown: bool,
) -> Result<Value, String> {
    let reference = target
        .contains('@')
        .then(|| ExactRef::parse(target))
        .transpose()?;
    let id = reference.map_or(target, |r| r.resource);
    snapshot.record(id)?;
    let mut value = adapter.detail(snapshot, id)?;
    if !value.is_object() {
        return Err("adapter detail must be a JSON object".into());
    }
    if let Some(reference) = reference {
        if markdown {
            Markdown::attach_selection(&mut value, reference)?;
        } else {
            value["selected"] = select_eagle(snapshot, reference)?;
        }
    }
    value["ref"] = json!(target);
    Ok(value)
}

fn select_eagle(snapshot: &Snapshot, reference: ExactRef<'_>) -> Result<Value, String> {
    let (version, member) = reference.locate(snapshot)?;
    Ok(match member {
        None => json!({
            "version":version.id,"members":version.members.iter().map(|m| &m.id).collect::<Vec<_>>(),
        }),
        Some(member) => json!({"member":member.id}),
    })
}

#[derive(Serialize)]
struct Brief<'a> {
    id: &'a str,
    title: Option<&'a str>,
    kind: RecordKind,
    tags: &'a [String],
    collections: &'a [String],
    versions: Vec<&'a str>,
}

impl<'a> From<&'a ProjectedRecord> for Brief<'a> {
    fn from(record: &'a ProjectedRecord) -> Self {
        Self {
            id: &record.id,
            title: record.title.as_deref(),
            kind: record.kind,
            tags: &record.tags,
            collections: &record.collections,
            versions: record
                .versions
                .iter()
                .map(|version| version.id.as_str())
                .collect(),
        }
    }
}

struct Candidate<'a> {
    record: &'a ProjectedRecord,
    hits: Vec<Hit<'a>>,
}

#[derive(Serialize)]
struct Hit<'a> {
    id: &'a str,
    #[serde(rename = "ref")]
    reference: String,
    fields: Vec<String>,
}

fn matching_refs<'a>(
    a: &Args,
    adapter: &dyn ReadAdapter,
    snapshot: &Snapshot,
    record: &'a ProjectedRecord,
    query: Option<&str>,
) -> Result<Vec<Hit<'a>>, String> {
    let Some(query) = query else {
        return Ok(default_hits(record));
    };
    let mut common = metadata_matches(record, query);
    let indexed = adapter.indexed_matches(&record.id, query)?;
    common.extend(
        indexed
            .iter()
            .filter(|f| !f.starts_with("record.versions["))
            .cloned(),
    );
    if a.body
        && adapter.detail(snapshot, &record.id)?["body"]
            .as_str()
            .is_some_and(|body| matches_query(body, query))
    {
        common.push("body".into());
    }
    if record.versions.is_empty() {
        return Ok((!common.is_empty())
            .then(|| hit(record, record.id.clone(), common))
            .into_iter()
            .collect());
    }
    let matches = VersionMatches {
        common,
        indexed,
        query,
    };
    Ok(record
        .versions
        .iter()
        .enumerate()
        .flat_map(|(i, version)| matches.hits(record, version, i))
        .collect())
}

fn default_hits(record: &ProjectedRecord) -> Vec<Hit<'_>> {
    if record.versions.is_empty() {
        return vec![hit(record, record.id.clone(), vec![])];
    }
    record
        .versions
        .iter()
        .map(|v| hit(record, format!("{}@{}", record.id, v.id), vec![]))
        .collect()
}

fn hit<'a>(record: &'a ProjectedRecord, reference: String, mut fields: Vec<String>) -> Hit<'a> {
    fields.sort();
    fields.dedup();
    Hit {
        id: &record.id,
        reference,
        fields,
    }
}

fn matches_query(text: &str, query: &str) -> bool {
    text.to_lowercase().contains(query)
}

fn metadata_matches(record: &ProjectedRecord, query: &str) -> Vec<String> {
    let mut fields = Vec::new();
    for (field, matched) in [
        ("id", matches_query(&record.id, query)),
        (
            "title",
            record
                .title
                .as_deref()
                .is_some_and(|title| matches_query(title, query)),
        ),
        (
            "tags",
            record.tags.iter().any(|tag| matches_query(tag, query)),
        ),
        (
            "collections",
            record
                .collections
                .iter()
                .any(|collection| matches_query(collection, query)),
        ),
        (
            "uses",
            record.uses.iter().any(|usage| matches_query(usage, query)),
        ),
    ] {
        if matched {
            fields.push(field.into());
        }
    }
    fields
}

struct VersionMatches<'a> {
    common: Vec<String>,
    indexed: Vec<String>,
    query: &'a str,
}

impl VersionMatches<'_> {
    fn hits<'a>(
        &self,
        record: &'a ProjectedRecord,
        version: &ProjectedVersion,
        index: usize,
    ) -> Vec<Hit<'a>> {
        let version_ref = format!("{}@{}", record.id, version.id);
        let matched_main = version
            .file
            .as_ref()
            .filter(|file| self.filename_matches(file));
        let fields = self.fields(version, index, matched_main.is_some());
        let mut hits = Vec::new();
        if !fields.is_empty() {
            hits.push(hit(record, version_ref.clone(), fields));
        }
        for member in &version.members {
            let fields = self.member_fields(member, matched_main);
            if !fields.is_empty() {
                hits.push(hit(record, format!("{version_ref}/{}", member.id), fields));
            }
        }
        hits
    }

    fn member_fields(
        &self,
        member: &ProjectedMember,
        matched_main: Option<&Object>,
    ) -> Vec<String> {
        let mut fields = Vec::new();
        if matches_query(&member.id, self.query) {
            fields.push("member".into());
        }
        if let MemberTarget::Object(file) = &member.target
            && self.filename_matches(file)
            && !matched_main.is_some_and(|main| main.same_original(file))
        {
            fields.push("filename".into());
        }
        fields
    }

    fn filename_matches(&self, file: &Object) -> bool {
        file.filename
            .as_deref()
            .is_some_and(|name| matches_query(name, self.query))
    }

    fn fields(&self, version: &ProjectedVersion, index: usize, filename: bool) -> Vec<String> {
        let prefix = format!("record.versions[{index}].");
        let mut fields = self.common.clone();
        fields.extend(
            self.indexed
                .iter()
                .filter(|f| f.starts_with(&prefix))
                .cloned(),
        );
        if matches_query(&version.id, self.query) {
            fields.push("version".into());
        }
        if filename {
            fields.push("filename".into());
        }
        fields
    }
}
