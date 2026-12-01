use super::registration::{ApprovedSource, SourceRoot};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

mod semantics;
use crate::request_yaml as yaml;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    library_id: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    path_root: Option<String>,
    #[serde(deserialize_with = "decode_operations")]
    operations: Vec<Operation>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub title: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub tags: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub collections: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub uses: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub body: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PackMember {
    pub id: String,
    pub target: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Operation {
    Register {
        #[serde(rename = "ref")]
        reference: String,
        source: String,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        expected_sha256: Option<String>,
        #[serde(default)]
        metadata: Metadata,
    },
    MetadataUpdate {
        id: String,
        expected: Metadata,
        set: Metadata,
    },
    RelationAdd {
        id: String,
        from: String,
        to: String,
        #[serde(rename = "type")]
        kind: String,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        role: Option<String>,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        order: Option<u64>,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        terminal: Option<bool>,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        evidence: Option<String>,
    },
    RelationUpdate {
        id: String,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        to: Option<String>,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        role: Option<String>,
    },
    RelationRemove {
        id: String,
    },
    PackCreate {
        #[serde(rename = "ref")]
        reference: String,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        title: Option<String>,
        members: Vec<PackMember>,
    },
}

fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

fn decode_operations<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Operation>, D::Error> {
    Vec::<serde_json::Value>::deserialize(d)?
        .into_iter()
        .enumerate()
        .map(|(i, value)| {
            serde_json::from_value(value)
                .map_err(|e| serde::de::Error::custom(format!("operation {}: {e}", i + 1)))
        })
        .collect()
}

impl Operation {
    pub fn action(&self) -> &'static str {
        match self {
            Self::Register { .. } => "register",
            Self::MetadataUpdate { .. } => "metadata-update",
            Self::RelationAdd { .. } => "relation-add",
            Self::RelationUpdate { .. } => "relation-update",
            Self::RelationRemove { .. } => "relation-remove",
            Self::PackCreate { .. } => "pack-create",
        }
    }

    fn definition(&self) -> Option<&str> {
        match self {
            Self::Register { reference, .. } | Self::PackCreate { reference, .. } => {
                Some(reference)
            }
            _ => None,
        }
    }

    fn unchecked(&self) -> Vec<&'static str> {
        let specific = match self {
            Self::Register { .. } => {
                "reference and object identity; registration uniqueness; whether a new resource requires a title"
            }
            Self::MetadataUpdate { .. } => "resource existence and expected metadata values",
            Self::RelationAdd { .. } => "endpoint existence and relation constraints",
            Self::RelationUpdate { .. } | Self::RelationRemove { .. } => {
                "relation existence, current facts, and constraints"
            }
            Self::PackCreate { .. } => {
                "target files and fingerprints; pack version availability; whether a new resource requires a title"
            }
        };
        vec![
            "library identity",
            "adapter capabilities",
            "existing state",
            "conflicts",
            "authorization",
            specific,
        ]
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Source {
    pub path: PathBuf,
    pub sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    status: &'static str,
    library_id: String,
    operations: Vec<PreviewItem>,
}

#[derive(Debug, Serialize)]
struct PreviewItem {
    index: usize,
    action: &'static str,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
    unchecked: Vec<&'static str>,
}

impl Request {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut value = yaml::document(text)?;
        normalize_registration_metadata(&mut value)?;
        let request: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        request.validate()?;
        Ok(request)
    }

    pub fn library_id(&self) -> &str {
        &self.library_id
    }

    pub(super) fn operations(&self) -> &[Operation] {
        &self.operations
    }

    pub fn preview(&self, request_file: &Path) -> Result<Preview, String> {
        let sources = self.sources(request_file, None)?;
        Ok(Preview {
            status: "static-passed",
            library_id: self.library_id.clone(),
            operations: self
                .operations
                .iter()
                .zip(sources)
                .enumerate()
                .map(|(i, (op, source))| {
                    let (source, sha256) = source.map_or((None, None), |s| {
                        let s = s.description();
                        (Some(s.path.clone()), Some(s.sha256.clone()))
                    });
                    PreviewItem {
                        index: i + 1,
                        action: op.action(),
                        reference: op.definition().map(str::to_owned),
                        source,
                        sha256,
                        unchecked: op.unchecked(),
                    }
                })
                .collect(),
        })
    }

    pub(in crate::resource_records::batch) fn sources(
        &self,
        request_file: &Path,
        library: Option<&Path>,
    ) -> Result<Vec<Option<ApprovedSource>>, String> {
        if !self
            .operations
            .iter()
            .any(|op| matches!(op, Operation::Register { .. }))
        {
            return Ok((0..self.operations.len()).map(|_| None).collect());
        }
        let request_file = std::path::absolute(request_file).map_err(|e| e.to_string())?;
        let dir = request_file
            .parent()
            .ok_or("request file has no parent directory")?;
        let root = SourceRoot::open(&dir.join(self.path_root.as_deref().unwrap_or(".")))
            .map_err(|e| format!("path_root: {e}"))?;
        self.operations
            .iter()
            .enumerate()
            .map(|(i, op)| match op {
                Operation::Register {
                    source,
                    expected_sha256,
                    ..
                } => root
                    .approve(Path::new(source), expected_sha256.as_deref(), library)
                    .map(Some)
                    .map_err(|e| format!("operation {}: {e}", i + 1)),
                _ => Ok(None),
            })
            .collect()
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        semantics::validate(self)
    }
}

// Public requests put register metadata beside ref/source. The typed operation
// and the private journal representation instead use the one Metadata struct.
fn normalize_registration_metadata(value: &mut serde_json::Value) -> Result<(), String> {
    let Some(operations) = value.get_mut("operations").and_then(|v| v.as_array_mut()) else {
        return Ok(()); // Shape errors are diagnosed by the typed decoder.
    };
    for (i, op) in operations.iter_mut().enumerate() {
        let Some(op) = op.as_object_mut() else {
            continue;
        };
        if op.get("action").and_then(|v| v.as_str()) != Some("register") {
            continue;
        }
        if op.contains_key("metadata") {
            return Err(format!(
                "operation {}: unknown field `metadata`; register metadata is top-level",
                i + 1
            ));
        }
        let mut metadata = std::mem::take(op);
        for key in ["action", "ref", "source", "expected_sha256"] {
            if let Some(value) = metadata.remove(key) {
                op.insert(key.into(), value);
            }
        }
        // Metadata's strict decoder, rather than a second field list here,
        // decides which of the remaining wire fields are accepted.
        op.insert("metadata".into(), serde_json::Value::Object(metadata));
    }
    Ok(())
}
