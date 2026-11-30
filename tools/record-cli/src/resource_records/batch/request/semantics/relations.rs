use super::{At, ExactRef, Operation, nonempty};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
enum Edge<'a> {
    Added {
        terminal: bool,
        slot: Option<(ExactRef<'a>, u64)>,
    },
    Removed,
}

fn check_type(
    kind: &str,
    role: Option<&str>,
    order: Option<u64>,
    terminal: bool,
) -> Result<(), String> {
    const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
    if !matches!(
        kind,
        "input"
            | "reference"
            | "version-parent"
            | "preview-of"
            | "member"
            | "selection"
            | "evidence"
            | "collection"
            | "parent"
    ) || (terminal && !matches!(kind, "input" | "reference" | "evidence"))
    {
        return Err("invalid relation type or terminal semantics".into());
    }
    if (kind == "input"
        && (role.is_none() || !order.is_some_and(|o| (1..=MAX_SAFE_INTEGER).contains(&o))))
        || (kind != "input" && order.is_some())
    {
        return Err("invalid input order or role".into());
    }
    check_text(role, "role")
}

#[derive(Default)]
pub(super) struct Relations<'a> {
    edges: HashMap<&'a str, Edge<'a>>,
    slots: HashSet<(ExactRef<'a>, u64)>,
}

impl<'a> Relations<'a> {
    pub(super) fn add(&mut self, op: &'a Operation, at: At<'_, '_>) -> Result<(), String> {
        let Operation::RelationAdd {
            id,
            from,
            to,
            kind,
            role,
            order,
            terminal,
            evidence,
        } = op
        else {
            unreachable!("checked operation kind")
        };
        let terminal = terminal.unwrap_or_default();
        let from = check_endpoints(at, id, from, to, terminal)?;
        check_type(kind, role.as_deref(), *order, terminal)?;
        check_text(evidence.as_deref(), "evidence")?;
        self.insert(id, from, *order, terminal)
    }

    fn insert(
        &mut self,
        id: &'a str,
        from: ExactRef<'a>,
        order: Option<u64>,
        terminal: bool,
    ) -> Result<(), String> {
        if matches!(self.edges.get(id), Some(Edge::Added { .. })) {
            return Err(format!("conflicting duplicate relation id: {id}"));
        }
        let slot = order.map(|o| (from, o));
        if slot.is_some_and(|key| !self.slots.insert(key)) {
            return Err(format!("conflicting input order for {from}"));
        }
        self.edges.insert(id, Edge::Added { terminal, slot });
        Ok(())
    }

    pub(super) fn update(
        &self,
        id: &str,
        to: Option<&str>,
        role: Option<&str>,
        at: At<'_, '_>,
    ) -> Result<(), String> {
        nonempty(id, "relation id")?;
        check_text(to, "to")?;
        check_text(role, "role")?;
        if to.is_none() && role.is_none() {
            return Err("relation update is empty".into());
        }
        if matches!(self.edges.get(id), Some(Edge::Removed)) {
            return Err(format!("relation {id} was removed"));
        }
        self.update_target(id, to, at)
    }

    fn update_target(&self, id: &str, to: Option<&str>, at: At<'_, '_>) -> Result<(), String> {
        let Some(to) = to else { return Ok(()) };
        match self.edges.get(id) {
            Some(Edge::Added {
                terminal: false, ..
            }) => at.reference(to, false),
            Some(Edge::Added { terminal: true, .. }) => Ok(()),
            None => ExactRef::parse(to).map_or(Ok(()), |target| at.check_reference(target, false)),
            Some(Edge::Removed) => unreachable!("checked relation state"),
        }
    }

    pub(super) fn remove(&mut self, id: &'a str) -> Result<(), String> {
        nonempty(id, "relation id")?;
        match self.edges.insert(id, Edge::Removed) {
            Some(Edge::Removed) => return Err(format!("relation {id} was already removed")),
            Some(Edge::Added {
                slot: Some(slot), ..
            }) => {
                self.slots.remove(&slot);
            }
            _ => {}
        }
        Ok(())
    }
}

fn check_endpoints<'a>(
    at: At<'_, '_>,
    id: &str,
    from: &'a str,
    to: &str,
    terminal: bool,
) -> Result<ExactRef<'a>, String> {
    nonempty(id, "relation id")?;
    nonempty(to, "relation target")?;
    let from = ExactRef::parse(from)?;
    at.check_reference(from, false)?;
    if !terminal {
        at.reference(to, false)?;
    }
    Ok(from)
}

fn check_text(value: Option<&str>, field: &str) -> Result<(), String> {
    if let Some(text) = value {
        nonempty(text, field)?;
    }
    Ok(())
}
