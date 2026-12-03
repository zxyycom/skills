//! Facts used to compare local manifests with verified fixed replicas.
use super::{Eagle, LocalIndex, LocalSnapshot, index, sha};
use crate::resource_records::eagle::valid_hash;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Mark {
    pub target_sha256: String,
    pub local_revision: String,
    pub manifest_sha256: String,
    pub high_water: u64,
    pub(super) facts: StableFacts,
}

impl Mark {
    pub fn local(snapshot: &LocalSnapshot) -> Result<Self, String> {
        Ok(Self {
            target_sha256: String::new(),
            local_revision: snapshot.projection.revision.clone(),
            manifest_sha256: manifest_digest(&snapshot.manifest)?,
            high_water: snapshot.manifest["idHighWater"]
                .as_u64()
                .ok_or("Eagle INVALID_INDEX: idHighWater")?,
            facts: StableFacts::capture(&snapshot.manifest),
        })
    }

    pub(super) fn valid(&self) -> bool {
        [
            &self.target_sha256,
            &self.local_revision,
            &self.manifest_sha256,
        ]
        .into_iter()
        .all(|s| valid_hash(s))
    }
}

fn manifest_digest(manifest: &Value) -> Result<String, String> {
    let mut canonical = manifest.clone();
    canonical.sort_all_objects();
    serde_json::to_vec(&canonical)
        .map(|bytes| sha(&bytes))
        .map_err(|e| e.to_string())
}

// Ordinary edits cannot delete an exact version, change its parent, or
// reassign a durable registration key. Mutable text/relations are not ancestry.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct StableFacts {
    parents: BTreeMap<String, Option<String>>,
    receipt_keys: BTreeMap<String, String>,
}

impl StableFacts {
    fn capture(manifest: &Value) -> Self {
        let parents = super::super::local_index::versions(manifest)
            .map(|(r, v)| (r, v["parent"].as_str().map(str::to_owned)))
            .collect();
        let mut receipt_keys = BTreeMap::new();
        if let Some(receipts) = manifest["receipts"].as_object() {
            for (key, value) in receipts {
                let identity = json!([value["requestHash"], value["summary"]["ref"]]);
                receipt_keys.insert(key.clone(), sha(identity.to_string().as_bytes()));
            }
        }
        Self {
            parents,
            receipt_keys,
        }
    }

    pub(super) fn extends(&self, previous: &Self) -> bool {
        previous
            .parents
            .iter()
            .all(|(r, p)| self.parents.get(r) == Some(p))
            && previous
                .receipt_keys
                .iter()
                .all(|(k, v)| self.receipt_keys.get(k) == Some(v))
    }
}

pub(super) struct Observed {
    pub mark: Mark,
    pub snapshot: LocalSnapshot,
    pub(super) parent: Option<String>,
}

impl Observed {
    pub fn read(local: &LocalIndex, eagle: &Eagle, item: &str) -> Result<Self, String> {
        let bytes = eagle.read_original_bytes(item, index::MAX_INDEX)?;
        Self::decode(local, eagle, item, bytes)
    }

    pub(super) fn decode(
        local: &LocalIndex,
        eagle: &Eagle,
        item: &str,
        bytes: Vec<u8>,
    ) -> Result<Self, String> {
        let (fixed, parent) = eagle.decode_fixed_with_parent(item, bytes)?;
        let mut plain = serde_json::to_vec(&fixed.manifest).map_err(|e| e.to_string())?;
        plain.push(b'\n');
        let snapshot = local.decode(plain)?;
        let mut mark = Mark::local(&snapshot)?;
        mark.target_sha256 = fixed.revision;
        Ok(Self {
            mark,
            snapshot,
            parent,
        })
    }
}
