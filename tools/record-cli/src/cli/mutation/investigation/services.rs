use super::*;

pub(super) fn stage(
    context: MutationContext<'_>,
    selectors: Vec<String>,
    scope: crate::stage::StageScope,
) -> i32 {
    let MutationContext {
        command,
        json,
        root,
        index_path,
        index_display,
        ..
    } = context;
    let result = if scope == crate::stage::StageScope::Index {
        crate::stage::index_scope::stage_index(
            &root,
            &index_path,
            &crate::domains::investigation::Definition,
            &selectors,
            |state| &state.name,
        )
    } else {
        crate::stage::investigation_scope::stage_investigations(
            &root,
            &index_path,
            &selectors,
            scope,
        )
    };
    output_stage(
        StageOutput {
            command,
            json,
            domain: Domain::Investigation,
            index_path: &index_path,
            index_display: &index_display,
            scope,
        },
        result,
    )
}

pub(super) fn sync_index(
    context: MutationContext<'_>,
    selectors: Vec<String>,
    preflight: bool,
) -> i32 {
    if selectors.is_empty() {
        sync_all(context, preflight)
    } else {
        sync_selected(context, selectors, preflight)
    }
}

fn sync_selected(context: MutationContext<'_>, selectors: Vec<String>, preflight: bool) -> i32 {
    let MutationContext {
        command,
        json,
        directory,
        root,
        index_display,
        ..
    } = context;
    let mut operation =
        crate::mutations::sync::investigation_selected_sync::SelectedInvestigationSyncOperation::new(
            directory,
            selectors.clone(),
        );
    if preflight {
        let result = operation.preflight(&root);
        emit_selected_sync_preflight(
            command,
            json,
            SelectedSyncContext {
                selectors: &selectors,
                mutation_scope: "investigation report index collection",
                report_count: operation.observed_baseline_count(),
                failure_state: operation.observed_failure_state(),
                selected_ids: operation.observed_selected_ids(),
                index_path: index_display.clone(),
                is_investigation: true,
            },
            result,
            |result| &result.warnings,
        )
    } else {
        let result = crate::transaction::run_transaction(&root, &mut operation);
        output_selected_sync_transaction(
            command,
            json,
            SelectedSyncContext {
                selectors: &selectors,
                mutation_scope: "investigation report index collection",
                report_count: operation.observed_baseline_count(),
                failure_state: operation.observed_failure_state(),
                selected_ids: operation.observed_selected_ids(),
                index_path: index_display.clone(),
                is_investigation: true,
            },
            result,
            |prepared, committed| {
                let sync = prepared.result(committed);
                (
                    serde_json::to_value(&sync).expect("typed sync result must serialize"),
                    sync.warnings,
                )
            },
        )
    }
}

fn sync_all(context: MutationContext<'_>, preflight: bool) -> i32 {
    let MutationContext {
        command,
        json,
        directory,
        root,
        ..
    } = context;
    let mut operation =
        crate::mutations::sync::investigation_sync::InvestigationSyncOperation { directory };
    if preflight {
        emit_sync_preflight(command, json, operation.preflight(&root), |result| {
            &result.warnings
        })
    } else {
        run_sync_transaction(
            ExecutionContext {
                command,
                json,
                root: &root,
            },
            &mut operation,
            |prepared, committed| {
                let sync = prepared.result(committed);
                (
                    serde_json::to_value(&sync).expect("typed sync result must serialize"),
                    sync.warnings,
                )
            },
        )
    }
}

pub(super) fn publish(
    context: &MutationContext<'_>,
    selectors: Vec<String>,
    preflight: bool,
    policy: &crate::resource_review::policy::Policy,
) -> Reply {
    let mut operation =
        crate::mutations::authoring::investigation_publish::InvestigationPublishOperation {
            collection: context.collection.clone(),
            selectors,
        };
    authoring::transaction(context, &mut operation, preflight, |prepared, phase| {
        let resources = crate::resource_review::review(
            &context.root,
            &context.directory,
            &prepared.resource_refs,
            policy,
            &Default::default(),
        );
        crate::cli::resource_review::print_review(&resources);
        let mut warnings = prepared.warnings.clone();
        warnings.extend(resources.warnings());
        let review = crate::mutations::relations::review(prepared.review, phase);
        (
            serde_json::json!({"preflight":preflight,"publishedIds":prepared.ids,"relationReview":review,"warnings":warnings,"resourceReview":resources}),
            prepared.warnings,
        )
    })
}
