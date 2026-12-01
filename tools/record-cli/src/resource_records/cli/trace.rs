use super::Args;
use crate::resource_records::projection::{
    Edge, ExactRef, MemberTarget, ProjectedMember, ProjectedVersion, RecordKind, Snapshot,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};

pub(super) fn run(a: &Args, snapshot: &Snapshot) -> Result<Value, String> {
    let anchor = &a.positionals[0];
    let types: Vec<&str> = if a.types.is_empty() {
        vec!["input", "preview-of", "version-parent"]
    } else {
        a.types.iter().map(String::as_str).collect()
    };
    let (canonical, resolved, starts) = anchors(snapshot, anchor, &types, a.include_members)?;
    let limits = Limits {
        nodes: a.nodes.unwrap_or(100),
        edges: a.edges.unwrap_or(200),
        depth: a.depth.unwrap_or(1),
    };
    let mut trace = Walk::new(snapshot, &types, limits, &canonical);
    let direction = a.direction.as_deref().unwrap_or("upstream");
    if direction != "downstream" {
        trace.walk(&starts, Direction::Upstream);
    }
    if direction != "upstream" {
        trace.walk(&starts, Direction::Downstream);
    }
    let terminals = trace
        .result
        .edges
        .iter()
        .filter(|e| e.edge.terminal.is_some())
        .count();
    Ok(json!({
        "anchor":canonical,"resolvedAnchor":resolved,"direction":direction,"edges":trace.result.edges,
        "nodes":trace.result.nodes.len(),"truncated":trace.result.truncated,"unexpandedTerminals":terminals,
        "limits":limits
    }))
}

fn anchors(
    snapshot: &Snapshot,
    input: &str,
    types: &[&str],
    include_members: bool,
) -> Result<Anchors, String> {
    if !input.contains('@') {
        return collection_anchors(snapshot, input);
    }
    let reference = ExactRef::parse(input)?;
    let (version, member) = reference.locate(snapshot)?;
    let canonical = reference.to_string();
    let resolved = resolve_anchor(snapshot, member, types)?
        .unwrap_or_else(|| reference_key(reference, version, member));
    let mut starts = vec![canonical.clone()];
    if resolved != canonical {
        starts.push(resolved.clone());
    }
    if include_members && reference.member.is_none() {
        starts.extend(member_keys(reference, version));
    }
    Ok((canonical, resolved, starts))
}

type Anchors = (String, String, Vec<String>);

fn collection_anchors(snapshot: &Snapshot, input: &str) -> Result<Anchors, String> {
    if snapshot.record(input)?.kind != RecordKind::Collection {
        return Err("trace a resource using its exact RESOURCE@VERSION reference".into());
    }
    Ok((input.into(), input.into(), vec![input.into()]))
}

fn member_keys(
    reference: ExactRef<'_>,
    version: &ProjectedVersion,
) -> impl Iterator<Item = String> {
    version
        .members
        .iter()
        .map(move |member| reference.with_member(&member.id).to_string())
        .chain(
            version
                .has_synthetic_main()
                .then(|| reference.with_member("main").to_string()),
        )
}

fn reference_key(
    reference: ExactRef<'_>,
    version: &ProjectedVersion,
    member: Option<&ProjectedMember>,
) -> String {
    if reference.member == Some("main")
        && member.is_none()
        && let Some(id) = &version.primary_member_id
    {
        // Markdown exposes the same sole file by its declared ID and /main.
        return reference.with_member(id).to_string();
    }
    reference.to_string()
}

fn resolve_anchor(
    snapshot: &Snapshot,
    member: Option<&ProjectedMember>,
    types: &[&str],
) -> Result<Option<String>, String> {
    if types.contains(&"member") {
        return Ok(None);
    }
    let Some(MemberTarget::Alias { reference, .. }) = member.map(|m| &m.target) else {
        return Ok(None);
    };
    let target = ExactRef::parse(reference)?;
    let (version, member) = target.locate(snapshot)?;
    Ok(Some(reference_key(target, version, member)))
}

#[derive(Clone, Copy, Serialize)]
struct Limits {
    nodes: usize,
    edges: usize,
    depth: usize,
}

#[derive(Clone, Copy)]
enum Direction {
    Upstream,
    Downstream,
}

#[derive(Serialize)]
struct MatchedEdge<'a> {
    #[serde(flatten)]
    edge: &'a Edge,
    #[serde(rename = "upstreamDepth", skip_serializing_if = "Option::is_none")]
    upstream: Option<usize>,
    #[serde(rename = "downstreamDepth", skip_serializing_if = "Option::is_none")]
    downstream: Option<usize>,
    direct: bool,
}

impl MatchedEdge<'_> {
    fn note(&mut self, direction: Direction, depth: usize) {
        let distance = match direction {
            Direction::Upstream => &mut self.upstream,
            Direction::Downstream => &mut self.downstream,
        };
        *distance = Some(distance.map_or(depth, |previous| previous.min(depth)));
        self.direct |= depth == 1;
    }
}

struct Walk<'a> {
    graph: Adjacency<'a>,
    result: ResultBudget<'a>,
}

struct Adjacency<'a> {
    edges: &'a [Edge],
    outbound: HashMap<&'a str, Vec<usize>>,
    inbound: HashMap<&'a str, Vec<usize>>,
    reused: &'a HashMap<String, String>,
}

struct ResultBudget<'a> {
    limits: Limits,
    nodes: HashSet<&'a str>,
    emitted: HashMap<usize, usize>,
    edges: Vec<MatchedEdge<'a>>,
    truncated: bool,
}

struct Step<'a> {
    index: usize,
    edge: &'a Edge,
    direction: Direction,
    depth: usize,
}

impl<'a> Adjacency<'a> {
    fn new(snapshot: &'a Snapshot, types: &[&str]) -> Self {
        let edges = &snapshot.edges;
        let mut graph = Self {
            edges,
            outbound: HashMap::new(),
            inbound: HashMap::new(),
            reused: &snapshot.version_index.reused,
        };
        for (i, edge) in edges.iter().enumerate() {
            if types.contains(&edge.kind.as_str()) {
                graph.outbound.entry(&edge.from).or_default().push(i);
                if let Some(to) = &edge.to {
                    graph.inbound.entry(to).or_default().push(i);
                }
            }
        }
        for outbound in graph.outbound.values_mut() {
            outbound.sort_by_key(|&i| edges[i].order.unwrap_or(u64::MAX));
        }
        graph
    }

    fn incident(&self, node: &str, direction: Direction) -> impl Iterator<Item = &usize> {
        let next = match direction {
            Direction::Upstream => self.outbound.get(node),
            Direction::Downstream => self.inbound.get(node),
        };
        // Reuse adds only original outbound evidence, not its lineage or users.
        let origin = match direction {
            Direction::Upstream => self.reused.get(node),
            Direction::Downstream => None,
        };
        let inherited = origin.and_then(|origin| self.outbound.get(origin.as_str()));
        next.into_iter()
            .flatten()
            .chain(inherited.into_iter().flatten().filter(|&&i| {
                matches!(
                    self.edges[i].kind.as_str(),
                    "input" | "reference" | "evidence"
                )
            }))
    }
}

impl<'a> Walk<'a> {
    fn new(snapshot: &'a Snapshot, types: &[&str], limits: Limits, anchor: &'a str) -> Self {
        Self {
            graph: Adjacency::new(snapshot, types),
            result: ResultBudget {
                limits,
                nodes: HashSet::from([anchor]),
                emitted: HashMap::new(),
                edges: Vec::new(),
                truncated: false,
            },
        }
    }

    fn walk(&mut self, starts: &[String], direction: Direction) {
        let mut visited: HashSet<_> = starts.iter().map(String::as_str).collect();
        // Start order is significant for sources with explicitly ordered inputs.
        let mut queue: VecDeque<_> = starts.iter().map(|node| (node.as_str(), 0)).collect();
        let mut emitted = HashSet::new();
        while let Some((node, depth)) = queue.pop_front() {
            for &i in self.graph.incident(node, direction) {
                if !emitted.insert(i) {
                    continue;
                }
                let edge = &self.graph.edges[i];
                let next = match direction {
                    Direction::Upstream => edge.to.as_deref(),
                    Direction::Downstream => Some(edge.from.as_str()),
                };
                let step = Step {
                    index: i,
                    edge,
                    direction,
                    depth: depth + 1,
                };
                if self.result.add(step)
                    && let Some(next) = next
                    && visited.insert(next)
                {
                    queue.push_back((next, depth + 1));
                }
            }
        }
    }
}

impl<'a> ResultBudget<'a> {
    fn add(&mut self, step: Step<'a>) -> bool {
        if step.depth > self.limits.depth
            || !self.emitted.contains_key(&step.index) && self.edges.len() >= self.limits.edges
            || !self.can_include(step.edge)
        {
            self.truncated = true;
            return false;
        }
        self.nodes.insert(&step.edge.from);
        self.nodes.extend(step.edge.to.as_deref());
        let index = self.emitted.entry(step.index).or_insert_with(|| {
            self.edges.push(MatchedEdge {
                edge: step.edge,
                upstream: None,
                downstream: None,
                direct: false,
            });
            self.edges.len() - 1
        });
        self.edges[*index].note(step.direction, step.depth);
        true
    }

    fn can_include(&self, edge: &Edge) -> bool {
        // Resolved aliases and inherited evidence can expose endpoints other
        // than the traversal anchor. Admit both endpoints or neither.
        let from = edge.from.as_str();
        let to = edge.to.as_deref().filter(|&to| to != from);
        let added = usize::from(!self.nodes.contains(from))
            + usize::from(to.is_some_and(|node| !self.nodes.contains(node)));
        added <= self.limits.nodes.saturating_sub(self.nodes.len())
    }
}

#[cfg(test)]
mod tests;
