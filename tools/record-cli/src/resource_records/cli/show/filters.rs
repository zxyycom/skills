use super::Args;
use crate::resource_records::projection::{ProjectedRecord, RecordKind, Snapshot};
use std::collections::{HashMap, HashSet};

pub(super) struct Filters<'a> {
    args: &'a Args,
    parents: HashMap<&'a str, &'a [String]>,
}

impl<'a> Filters<'a> {
    pub(super) fn new(args: &'a Args, snapshot: &'a Snapshot) -> Self {
        let parents = if args.collection.is_some() && args.descendants {
            snapshot
                .records
                .iter()
                .filter(|r| r.kind == RecordKind::Collection)
                .map(|r| (r.id.as_str(), r.collections.as_slice()))
                .collect()
        } else {
            HashMap::new()
        };
        Self { args, parents }
    }

    pub(super) fn matches(&self, record: &ProjectedRecord) -> bool {
        let a = self.args;
        a.kind
            .as_deref()
            .is_none_or(|kind| (kind == "collection") == (record.kind == RecordKind::Collection))
            && a.tags.iter().all(|tag| record.tags.contains(tag))
            && a.slot
                .as_ref()
                .is_none_or(|slot| record.uses.contains(slot))
            && a.collection
                .as_deref()
                .is_none_or(|target| self.in_collection(record, target))
    }

    fn in_collection(&self, record: &ProjectedRecord, target: &str) -> bool {
        let mut pending: Vec<_> = if record.kind == RecordKind::Collection {
            vec![record.id.as_str()]
        } else {
            record.collections.iter().map(String::as_str).collect()
        };
        let mut seen = HashSet::new();
        while let Some(id) = pending.pop() {
            if target == id {
                return true;
            }
            if let Some(parents) = self.parents.get(id)
                && seen.insert(id)
            {
                pending.extend(parents.iter().map(String::as_str));
            }
        }
        false
    }
}
