//! The accepted action names and their field decoders, by record domain.
use super::*;

pub(super) const DECISION: &[Action<DecisionCommand>] = &[
    ("new", decision_new),
    ("publish", |f| {
        Ok(DecisionCommand::Publish {
            selector: f.identity("selector")?,
            alignment: f.alignment("alignment")?,
            keep_unrecorded_history: f.flag("keep_unrecorded_history")?,
            preflight: false,
        })
    }),
    ("set-relations", |f| {
        Ok(DecisionCommand::SetRelations {
            groups: groups(f.required("sources")?, decision_kind)?,
            preflight: false,
        })
    }),
    ("rename", |f| {
        Ok(DecisionCommand::Rename {
            source: f.identity("selector")?,
            target: f.identity("to")?,
            rename_recorded: f.flag("rename_recorded_decision")?,
            preflight: false,
        })
    }),
    ("discard", |f| {
        Ok(DecisionCommand::Discard {
            selector: f.identity("selector")?,
            delete_recorded: f.flag("delete_recorded")?,
        })
    }),
    ("mark-aligned", |f| {
        Ok(DecisionCommand::MarkAligned {
            selector: f.identity("selector")?,
        })
    }),
    ("archive", |f| {
        Ok(DecisionCommand::Archive {
            selectors: f.unique_identifiers("selectors")?,
            keep_unrecorded_history: f.flag("keep_unrecorded_history")?,
        })
    }),
    ("reactivate", |f| {
        Ok(DecisionCommand::Reactivate {
            selector: f.identity("selector")?,
            alignment: f.alignment("alignment")?,
            preflight: false,
        })
    }),
    ("evolve", evolve),
];

pub(super) const INVESTIGATION: &[Action<InvestigationCommand>] = &[
    ("new", investigation_new),
    ("publish", |f| {
        Ok(InvestigationCommand::Publish {
            selectors: f.unique_identifiers("selectors")?,
            preflight: false,
        })
    }),
    ("set-relations", |f| {
        Ok(InvestigationCommand::SetRelations {
            groups: groups(f.required("sources")?, investigation_kind)?,
            preflight: false,
        })
    }),
    ("rename", investigation_rename),
    ("discard", |f| {
        Ok(InvestigationCommand::Discard {
            selector: f.identity("selector")?,
            delete_recorded: f.flag("delete_recorded")?,
            delete_owned_resources: f.flag("delete_owned_resources")?,
        })
    }),
];

fn decision_new(f: &mut Fields) -> Result<DecisionCommand, String> {
    let selector = f.identity("name")?;
    let mut projection = |key| {
        f.validated_text(
            key,
            domains::decision::valid_projection_text,
            "must be single-line and contain 4 to 100 code points",
        )
    };
    let title = projection("title")?;
    let purpose = projection("purpose")?;
    let background = projection("background")?;
    let decision = projection("decision")?;
    Ok(DecisionCommand::New {
        selector,
        title,
        purpose,
        background,
        decision,
        tags: f.unique_identifiers("tags")?,
        relations: f.relations(decision_kind)?,
        preflight_alignment: f
            .take::<String>("preflight_alignment")?
            .map(|s| alignment(&s).map_err(|e| e.0))
            .transpose()?,
    })
}

fn investigation_new(f: &mut Fields) -> Result<InvestigationCommand, String> {
    let selector = f.identity("name")?;
    let rule =
        "must be nonempty, single-line and trimmed, without U+0000–U+001F control characters";
    let title = f.validated_text("title", domains::investigation::valid_header_text, rule)?;
    let question = f.validated_text("question", domains::investigation::valid_header_text, rule)?;
    let tags = f.unique_identifiers("tags")?;
    let relations = f.relations(investigation_kind)?;
    let formed_at: Option<String> = f.take("formed_at")?;
    if formed_at
        .as_ref()
        .is_some_and(|s| !domains::valid_timestamp(s))
    {
        return Err("invalid formed_at".into());
    }
    if formed_at
        .as_ref()
        .is_some_and(|s| !domains::investigation::identity_date_matches(&selector, s))
    {
        return Err("name date must match the UTC date of formed_at".into());
    }
    Ok(InvestigationCommand::New {
        selector,
        title,
        question,
        tags,
        relations,
        formed_at,
    })
}

fn investigation_rename(f: &mut Fields) -> Result<InvestigationCommand, String> {
    let report = f.take::<bool>("rename_recorded_report")?;
    let candidate = f.take::<bool>("rename_recorded_candidate")?;
    if report.is_some() && candidate.is_some() {
        return Err(
            "rename_recorded_report and rename_recorded_candidate are mutually exclusive".into(),
        );
    }
    Ok(InvestigationCommand::Rename {
        source: f.identity("selector")?,
        target: f.identity("to")?,
        rename_recorded_report: report.unwrap_or(false),
        rename_recorded_candidate: candidate.unwrap_or(false),
        preflight: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSuccessor {
    selector: String,
    alignment: String,
    #[serde(default, deserialize_with = "present")]
    relations: Option<Vec<Edge>>,
}

fn evolve(f: &mut Fields) -> Result<DecisionCommand, String> {
    let (successors, relations) = evolution_successors(f.required("successors")?)?;
    let discard = f
        .take("discard")?
        .map(|s| identity(s, "discard"))
        .transpose()?;
    let delete_recorded = f.take::<bool>("delete_recorded")?;
    if delete_recorded.is_some() && discard.is_none() {
        return Err("delete_recorded requires discard".into());
    }
    Ok(DecisionCommand::Evolve {
        successors,
        discard,
        relations,
        delete_recorded: delete_recorded.unwrap_or(false),
        keep_unrecorded_history: f.flag("keep_unrecorded_history")?,
        preflight: false,
    })
}

fn evolution_successors(
    input: Vec<WireSuccessor>,
) -> Result<(Vec<Successor>, DecisionRelationOverride), String> {
    if input.is_empty() {
        return Err("successors must be nonempty".into());
    }
    let mut successors = Vec::new();
    let mut overrides = Vec::new();
    let mut seen = HashSet::new();
    for s in input {
        let selector = identity(s.selector, "successor selector")?;
        if !seen.insert(selector.clone()) {
            return Err("duplicate successor".into());
        }
        let alignment = alignment(&s.alignment).map_err(|e| e.0)?;
        if let Some(relations) = s.relations {
            overrides.push(RelationGroup {
                source: selector.clone(),
                relations: edges(relations, decision_kind)?,
            });
        }
        successors.push(Successor {
            selector,
            alignment,
        });
    }
    let relations = if overrides.is_empty() {
        DecisionRelationOverride::Preserve
    } else {
        DecisionRelationOverride::Groups(overrides)
    };
    Ok((successors, relations))
}
