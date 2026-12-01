//! Typed operations. Public register/update selectors are decoded in wire.
use super::present;
use serde::{Deserialize, Serialize};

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
    Successor {
        request_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        batch_context: Option<String>,
        // Request::parse binds the declared relative root, never a host path.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path_root: Option<String>,
        successor_of: String,
        #[serde(default)]
        set: Metadata,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        target_id: Option<String>,
        #[serde(default)]
        make_current: bool,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        source: Option<String>,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        expected_sha256: Option<String>,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        replace_member: Option<String>,
    },
    RegisterAuto {
        request_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        batch_context: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path_root: Option<String>,
        source: String,
        #[serde(
            default,
            deserialize_with = "present",
            skip_serializing_if = "Option::is_none"
        )]
        expected_sha256: Option<String>,
        metadata: Metadata,
    },
    MetadataUpdateRef {
        #[serde(rename = "ref")]
        reference: String,
        expected: Metadata,
        set: Metadata,
    },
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
