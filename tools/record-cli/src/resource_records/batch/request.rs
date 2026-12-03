use super::registration::{ApprovedSource, SourceRoot};
use crate::request_yaml;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

mod body_file;
mod operation;
mod semantics;
pub use operation::{Metadata, Operation, PackMember};
mod wire;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    library_id: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    expected_index_sha256: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    request_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    path_root: Option<String>,
    #[serde(deserialize_with = "decode_operations")]
    operations: Vec<Operation>,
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
            Self::Register { .. } | Self::RegisterAuto { .. } | Self::Successor { .. } => {
                "register"
            }
            Self::MetadataUpdate { .. } | Self::MetadataUpdateRef { .. } => "metadata-update",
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

    pub(super) fn needs_plan(&self) -> bool {
        matches!(self, Self::RegisterAuto { .. } | Self::Successor { .. })
    }

    fn source_file(&self) -> Option<(&str, Option<&str>)> {
        match self {
            Self::Register {
                source,
                expected_sha256,
                ..
            }
            | Self::RegisterAuto {
                source,
                expected_sha256,
                ..
            }
            | Self::Successor {
                source: Some(source),
                expected_sha256,
                ..
            } => Some((source, expected_sha256.as_deref())),
            _ => None,
        }
    }

    fn unchecked(&self) -> Vec<&'static str> {
        let specific = match self {
            Self::Register { .. } => {
                "reference and object identity; registration uniqueness; whether a new resource requires a title"
            }
            Self::RegisterAuto { .. } | Self::Successor { .. } => {
                "published receipt, version baseline, current version, allocation and member bindings"
            }
            Self::MetadataUpdate { .. } | Self::MetadataUpdateRef { .. } => {
                "resource existence and expected metadata values"
            }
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
        Self::parse_wire(request_yaml::document(text)?, false)
    }

    pub(in crate::resource_records) fn parse_eagle(
        text: &str,
        file: &Path,
        library: Option<&Path>,
    ) -> Result<Self, String> {
        let mut value = request_yaml::document(text)?;
        body_file::resolve(&mut value, file, library)?;
        Self::parse_wire(value, true)
    }

    fn parse_wire(mut value: serde_json::Value, eagle: bool) -> Result<Self, String> {
        if let Some(guard) = value.get("expected_index_sha256") {
            if !eagle {
                return Err("unknown field `expected_index_sha256`".into());
            }
            if !guard
                .as_str()
                .is_some_and(crate::resource_records::byte_copy::valid_sha256)
            {
                return Err(
                    "expected_index_sha256 must be 64 lowercase hexadecimal characters".into(),
                );
            }
        }
        wire::normalize(&mut value)?;
        let mut request: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        request.validate()?;
        // The adapter hashes the operation, not the surrounding document.
        // Bind only the validated, caller-declared string. An omitted root
        // stays absent, including when the request is moved to another host.
        for op in &mut request.operations {
            if let Operation::Successor { path_root, .. }
            | Operation::RegisterAuto { path_root, .. } = op
            {
                path_root.clone_from(&request.path_root);
            }
        }
        Ok(request)
    }

    pub fn library_id(&self) -> &str {
        &self.library_id
    }

    pub(in crate::resource_records) fn expected_index_sha256(&self) -> Option<&str> {
        self.expected_index_sha256.as_deref()
    }

    pub(in crate::resource_records) fn operations(&self) -> &[Operation] {
        &self.operations
    }

    pub(in crate::resource_records) fn execution_operations(
        &self,
        hashes: &[Option<&str>],
    ) -> Result<Vec<Operation>, String> {
        use sha2::{Digest, Sha256};
        let mut operations = self.operations.clone();
        if self.request_id.is_some() {
            let mut content = self.clone();
            // Authorization of a particular base is not part of the import identity.
            content.expected_index_sha256 = None;
            let bytes = serde_json::to_vec(&(&content, hashes)).map_err(|e| e.to_string())?;
            let context = format!("{:x}", Sha256::digest(bytes));
            for op in &mut operations {
                match op {
                    Operation::Successor { batch_context, .. }
                    | Operation::RegisterAuto { batch_context, .. } => {
                        *batch_context = Some(context.clone())
                    }
                    _ => {
                        return Err(
                            "batch request_id only supports keyed register operations".into()
                        );
                    }
                }
            }
        }
        Ok(operations)
    }

    #[cfg(test)]
    pub fn preview(&self, request_file: &Path) -> Result<Preview, String> {
        self.precheck(request_file, None)
    }

    pub(in crate::resource_records) fn precheck(
        &self,
        request_file: &Path,
        library: Option<&Path>,
    ) -> Result<Preview, String> {
        let sources = self.sources(request_file, library)?;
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
        if !self.operations.iter().any(|op| op.source_file().is_some()) {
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
            .map(|(i, op)| match op.source_file() {
                Some((source, expected_sha256)) => root
                    .approve(Path::new(source), expected_sha256, library)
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
