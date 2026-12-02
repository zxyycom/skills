//! Strict YAML decoding into domain commands, without reconstructing CLI arguments.
use super::*;
use crate::domains::{self, JsTrim};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value};

mod actions;

type Action<T> = (&'static str, fn(&mut Fields) -> Result<T, String>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    operations: Vec<Value>,
}

pub(crate) struct Item {
    pub action: &'static str,
    pub command: MutationCommand,
}

pub(crate) fn decode(domain: Domain, text: &str) -> Result<Vec<Item>, String> {
    let request: Request =
        serde_json::from_value(crate::request_yaml::document(text)?).map_err(|e| e.to_string())?;
    if request.operations.is_empty() {
        return Err("operations must be nonempty".into());
    }
    request
        .operations
        .into_iter()
        .enumerate()
        .map(|(i, v)| item(domain, v).map_err(|e| format!("operation {}: {e}", i + 1)))
        .collect()
}

struct Fields(Map<String, Value>);
impl Fields {
    fn decode<T>(
        &mut self,
        name: &str,
        actions: &[Action<T>],
    ) -> Result<(&'static str, T), String> {
        let &(action, decode) = actions
            .iter()
            .find(|(action, _)| *action == name)
            .ok_or_else(|| format!("unsupported batch action: {name}"))?;
        Ok((action, decode(self)?))
    }

    fn unique_identifiers(&mut self, key: &str) -> Result<Vec<String>, String> {
        let values: Vec<String> = self.required(key)?;
        unique(&values, key)?;
        Ok(values)
    }

    fn relations<T>(
        &mut self,
        kind: fn(&str) -> Result<T, ArgumentError>,
    ) -> Result<Vec<Relation<T>>, String> {
        edges(self.take("relations")?.unwrap_or_default(), kind)
    }

    fn take<T: DeserializeOwned>(&mut self, key: &str) -> Result<Option<T>, String> {
        self.0
            .remove(key)
            .map(|v| serde_json::from_value(v).map_err(|e| format!("{key}: {e}")))
            .transpose()
    }
    fn required<T: DeserializeOwned>(&mut self, key: &str) -> Result<T, String> {
        self.take(key)?
            .ok_or_else(|| format!("missing field: {key}"))
    }
    fn text(&mut self, key: &str) -> Result<String, String> {
        nonempty(self.required(key)?, key)
    }
    fn validated_text(
        &mut self,
        key: &str,
        valid: fn(&str) -> bool,
        rule: &str,
    ) -> Result<String, String> {
        let value: String = self.required(key)?;
        if !valid(&value) {
            return Err(format!("{key} {rule}"));
        }
        Ok(value)
    }
    fn identity(&mut self, key: &str) -> Result<String, String> {
        identity(self.text(key)?, key)
    }
    fn flag(&mut self, key: &str) -> Result<bool, String> {
        Ok(self.take(key)?.unwrap_or(false))
    }
    fn alignment(&mut self, key: &str) -> Result<Alignment, String> {
        alignment(&self.text(key)?).map_err(|e| e.0)
    }
}
fn nonempty(s: String, field: &str) -> Result<String, String> {
    if s.trim().is_empty() {
        Err(format!("{field} must be nonempty"))
    } else {
        Ok(s)
    }
}
fn identity(s: String, field: &str) -> Result<String, String> {
    if crate::domains::is_kebab(&s) {
        Ok(s)
    } else {
        Err(format!("invalid {field}"))
    }
}
fn unique(values: &[String], field: &str) -> Result<(), String> {
    if values.is_empty()
        || values.iter().any(|s| !crate::domains::is_kebab(s))
        || values.iter().collect::<HashSet<_>>().len() != values.len()
    {
        Err(format!("invalid or duplicate {field}"))
    } else {
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edge {
    #[serde(rename = "type")]
    kind: String,
    target: String,
    #[serde(default, deserialize_with = "present")]
    summary: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    selector: String,
    relations: Vec<Edge>,
}
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}
fn edges<T>(
    edges: Vec<Edge>,
    kind: fn(&str) -> Result<T, ArgumentError>,
) -> Result<Vec<Relation<T>>, String> {
    let mut seen = HashSet::new();
    edges
        .into_iter()
        .map(|e| {
            let target = identity(e.target, "relation target")?;
            if !seen.insert(target.clone()) {
                return Err("duplicate relation target".into());
            }
            if e.summary
                .as_ref()
                .is_some_and(|s| !domains::valid_relation_summary_text(s.js_trim()))
            {
                return Err(
                    "relation summary must be single-line and at most 40 code points".into(),
                );
            }
            Ok(Relation {
                kind: kind(&e.kind).map_err(|e| e.0)?,
                target,
                summary: e.summary,
                summary_selector: None,
            })
        })
        .collect()
}
fn groups<T>(
    sources: Vec<Source>,
    kind: fn(&str) -> Result<T, ArgumentError>,
) -> Result<Vec<RelationGroup<T>>, String> {
    if sources.is_empty() {
        return Err("sources must be nonempty".into());
    }
    let mut seen = HashSet::new();
    sources
        .into_iter()
        .map(|s| {
            let source = identity(s.selector, "source selector")?;
            if !seen.insert(source.clone()) {
                return Err("duplicate source".into());
            }
            Ok(RelationGroup {
                source,
                relations: edges(s.relations, kind)?,
            })
        })
        .collect()
}
fn item(domain: Domain, value: Value) -> Result<Item, String> {
    let Value::Object(map) = value else {
        return Err("expected an operation mapping".into());
    };
    let mut fields = Fields(map);
    let name: String = fields.required("action")?;
    let (action, command) = match domain {
        Domain::Decision => fields
            .decode(&name, actions::DECISION)
            .map(|(action, command)| (action, MutationCommand::Decision(command)))?,
        Domain::Investigation => fields
            .decode(&name, actions::INVESTIGATION)
            .map(|(action, command)| (action, MutationCommand::Investigation(command)))?,
    };
    if let Some(key) = fields.0.keys().next() {
        return Err(format!("unknown field for {action}: {key}"));
    }
    Ok(Item { action, command })
}
