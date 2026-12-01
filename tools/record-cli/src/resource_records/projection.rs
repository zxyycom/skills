//! One verified adapter revision per daily command. Locators never enter query output.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, fmt, io::Read};

pub(super) trait ReadAdapter {
    fn current(&self) -> Result<Snapshot, String>;
    fn detail(&self, snapshot: &Snapshot, id: &str) -> Result<Value, String>;
    /// Open an unread stream; fetch verifies its digest while copying into private staging.
    fn open_object(&self, snapshot: &Snapshot, object: &Object) -> Result<Box<dyn Read>, String>;

    fn indexed_matches(&self, _id: &str, _query: &str) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn verify_fetch(&self, _snapshot: &Snapshot, _id: &str) -> Result<(), String> {
        Ok(())
    }
}

pub(super) struct Snapshot {
    pub library_id: String,
    pub revision: String,
    pub records: Vec<ProjectedRecord>,
    pub edges: Vec<Edge>,
    pub version_index: VersionIndex,
}

/// Present only when a backend attests version-specific facts.
#[derive(Default)]
pub(super) struct VersionIndex {
    pub versions: HashMap<String, VersionFacts>,
    /// Additional *upstream provenance* sources, never downstream aliases.
    pub reused: HashMap<String, String>,
}

pub(super) struct VersionFacts {
    pub snapshot: VersionMetadata,
    pub current: Option<bool>,
    pub parent: Option<String>,
    pub legacy_basis: bool,
}

#[derive(Serialize, Deserialize)]
pub(super) struct VersionMetadata {
    pub title: String,
    pub tags: Vec<String>,
    pub collections: Vec<String>,
    pub uses: Vec<String>,
    pub body: String,
}

pub(super) struct ProjectedRecord {
    pub id: String,
    pub title: Option<String>,
    pub indexed_body: Option<String>,
    pub kind: RecordKind,
    pub tags: Vec<String>,
    pub collections: Vec<String>,
    pub uses: Vec<String>,
    pub versions: Vec<ProjectedVersion>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum RecordKind {
    Collection,
    Resource,
}

pub(super) struct ProjectedVersion {
    pub id: String,
    pub file: Option<Object>,
    /// The authored ID when a sole Markdown file is also exposed as the primary.
    pub primary_member_id: Option<String>,
    pub members: Vec<ProjectedMember>,
}

impl ProjectedVersion {
    pub fn single_file(&self) -> Option<&Object> {
        self.file
            .as_ref()
            .filter(|_| match self.members.as_slice() {
                [] => true,
                [only] => Some(only.id.as_str()) == self.primary_member_id.as_deref(),
                _ => false,
            })
    }

    pub fn has_synthetic_main(&self) -> bool {
        self.file.is_some() && !self.members.iter().any(|member| member.id == "main")
    }
}

pub(super) struct ProjectedMember {
    pub id: String,
    pub target: MemberTarget,
}

pub(super) enum MemberTarget {
    Object(Object),
    Alias {
        reference: String,
        sha256: Option<String>,
        role: Option<String>,
    },
}

#[derive(Clone)]
pub(super) struct Object {
    pub locator: String,
    pub sha256: String,
    pub filename: Option<String>,
}

impl Object {
    // Equal bytes alone do not identify an original, and an empty locator is not evidence.
    pub fn same_original(&self, other: &Self) -> bool {
        !self.locator.is_empty() && self.locator == other.locator && self.sha256 == other.sha256
    }
}

#[derive(Serialize)]
pub(super) struct Edge {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub from: String,
    pub to: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<u64>,
    pub evidence: Option<Value>,
    pub terminal: Option<Value>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct ExactRef<'a> {
    pub resource: &'a str,
    pub version: &'a str,
    pub member: Option<&'a str>,
}

pub(super) fn component(text: &str) -> bool {
    !text.is_empty()
        && !matches!(text, "." | "..")
        && !text
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "@#/\\:".contains(c))
}

impl<'a> ExactRef<'a> {
    pub fn parse(text: &'a str) -> Result<Self, String> {
        let (resource, rest) = text
            .split_once('@')
            .ok_or("expected RESOURCE@VERSION[/MEMBER]")?;
        let (version, member) = rest
            .split_once(['/', '#'])
            .map_or((rest, None), |(v, m)| (v, Some(m)));
        if !component(resource) || !component(version) || member.is_some_and(|m| !component(m)) {
            return Err(format!("invalid exact resource reference {text:?}"));
        }
        Ok(Self {
            resource,
            version,
            member,
        })
    }

    pub fn whole(self) -> Self {
        Self {
            member: None,
            ..self
        }
    }

    pub fn version_ref(self) -> String {
        self.whole().to_string()
    }

    pub fn for_version(record: &'a ProjectedRecord, version: &'a ProjectedVersion) -> Self {
        Self {
            resource: &record.id,
            version: &version.id,
            member: None,
        }
    }

    pub fn with_member(self, member: &'a str) -> Self {
        Self {
            member: Some(member),
            ..self
        }
    }

    pub fn locate(
        self,
        snapshot: &'a Snapshot,
    ) -> Result<(&'a ProjectedVersion, Option<&'a ProjectedMember>), String> {
        let record = snapshot.record(self.resource)?;
        let version = record
            .versions
            .iter()
            .find(|v| v.id == self.version)
            .ok_or_else(|| format!("version not found: {}", self.version_ref()))?;
        let member = self
            .member
            .and_then(|id| version.members.iter().find(|m| m.id == id));
        if member.is_none()
            && let Some(id) = self.member
            && !(id == "main" && version.file.is_some())
        {
            return Err(format!("member not found: {self}"));
        }
        Ok((version, member))
    }
}

impl fmt::Display for ExactRef<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.resource, self.version)?;
        if let Some(member) = self.member {
            write!(f, "/{member}")?;
        }
        Ok(())
    }
}

impl Snapshot {
    pub fn record(&self, id: &str) -> Result<&ProjectedRecord, String> {
        self.records
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| format!("record not found: {id}"))
    }
}
