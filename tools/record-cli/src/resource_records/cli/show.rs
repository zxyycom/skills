mod detail;
mod filters;

use super::{Args, Output, PageWindow, markdown::Markdown};
use crate::resource_records::projection::{
    ExactRef, MemberTarget, Object, ProjectedMember, ProjectedRecord, ProjectedVersion,
    ReadAdapter, RecordKind, Snapshot, VersionMetadata,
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
        return detail::run(adapter, snapshot, target, markdown.is_some()).map(Output::Json);
    }
    let markdown_body = a.body && markdown.is_some();
    let (page, window) = search_page(a, adapter, snapshot, markdown_body)?;
    if let (false, Some(view), Some(markdown)) = (a.json, a.view, markdown) {
        let ids: Vec<_> = page.iter().map(|item| item.record.id.as_str()).collect();
        return markdown.render_page(&ids, window, view).map(Output::Text);
    }
    Ok(Output::Json(page_json(
        &page,
        window,
        markdown_body,
        markdown.is_some(),
    )))
}

fn search_page<'a>(
    a: &Args,
    adapter: &dyn ReadAdapter,
    snapshot: &'a Snapshot,
    markdown_body: bool,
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
        let hits = if !snapshot.version_index.versions.is_empty() && !record.versions.is_empty() {
            versioned_hits(snapshot, record, &filters, query.as_deref())
        } else if filters.matches(record, None) {
            matching_refs(adapter, snapshot, record, query.as_deref(), markdown_body)?
        } else {
            continue;
        };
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

fn page_json(
    page: &[Candidate<'_>],
    window: PageWindow,
    markdown_body: bool,
    markdown: bool,
) -> Value {
    let records: Vec<_> = page.iter().map(|item| Brief::from(item.record)).collect();
    let hits: Vec<_> = page.iter().flat_map(|item| &item.hits).collect();
    json!({
        "records":records, "hits":hits, "total":window.total, "offset":window.offset, "limit":window.limit,
        "truncated":window.total > window.offset.saturating_add(page.len()),
        "coverage":if markdown_body {"index-and-markdown-body"} else {"index"},
        "freshness":if markdown {"unchecked"} else {"current-index"},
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
    adapter: &dyn ReadAdapter,
    snapshot: &Snapshot,
    record: &'a ProjectedRecord,
    query: Option<&str>,
    markdown_body: bool,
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
    if markdown_body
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
        .map(|v| hit(record, ExactRef::for_version(record, v).to_string(), vec![]))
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

fn versioned_hits<'a>(
    snapshot: &Snapshot,
    record: &'a ProjectedRecord,
    filters: &Filters<'_>,
    query: Option<&str>,
) -> Vec<Hit<'a>> {
    let mut hits = Vec::new();
    for (i, version) in record.versions.iter().enumerate() {
        let endpoint = ExactRef::for_version(record, version).to_string();
        let meta = &snapshot.version_index.versions[&endpoint].snapshot;
        if !filters.matches(record, Some(meta)) {
            continue;
        }
        if let Some(query) = query {
            let common = match_metadata(&record.id, Metadata::version(meta), query);
            hits.extend(
                VersionMatches {
                    common,
                    indexed: Vec::new(),
                    query,
                }
                .hits(record, version, i),
            );
        } else {
            hits.push(hit(record, endpoint, vec![]));
        }
    }
    hits
}

struct Metadata<'a> {
    title: Option<&'a str>,
    body: Option<&'a str>,
    tags: &'a [String],
    collections: &'a [String],
    uses: &'a [String],
}

impl<'a> Metadata<'a> {
    fn version(value: &'a VersionMetadata) -> Self {
        Self {
            title: Some(&value.title),
            body: Some(&value.body),
            tags: &value.tags,
            collections: &value.collections,
            uses: &value.uses,
        }
    }

    fn record(record: &'a ProjectedRecord) -> Self {
        Self {
            title: record.title.as_deref(),
            body: record.indexed_body.as_deref(),
            tags: &record.tags,
            collections: &record.collections,
            uses: &record.uses,
        }
    }
}

fn metadata_matches(record: &ProjectedRecord, query: &str) -> Vec<String> {
    match_metadata(&record.id, Metadata::record(record), query)
}

fn match_metadata(id: &str, record: Metadata<'_>, query: &str) -> Vec<String> {
    let mut fields = Vec::new();
    for (field, matched) in [
        ("id", matches_query(id, query)),
        (
            "title",
            record
                .title
                .is_some_and(|title| matches_query(title, query)),
        ),
        (
            "body",
            record.body.is_some_and(|body| matches_query(body, query)),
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
        let reference = ExactRef::for_version(record, version);
        let matched_main = version
            .file
            .as_ref()
            .filter(|file| self.filename_matches(file));
        let explicit_main = matched_main.is_some() && version.single_file().is_none();
        let fields = self.fields(version, index, matched_main.is_some() && !explicit_main);
        let mut hits = Vec::new();
        if !fields.is_empty() {
            hits.push(hit(record, reference.to_string(), fields));
        }
        if explicit_main {
            hits.push(hit(
                record,
                reference.with_member("main").to_string(),
                vec!["filename".into()],
            ));
        }
        for member in &version.members {
            let fields = self.member_fields(member, matched_main);
            if !fields.is_empty() {
                hits.push(hit(
                    record,
                    reference.with_member(&member.id).to_string(),
                    fields,
                ));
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
