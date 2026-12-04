//! Plan and commit the entire local transaction. Eagle effects have independent receipts.
mod claims;
mod plan;
#[cfg(test)]
mod tests;

use self::{claims::Claims, plan::Candidate};
use super::{
    Eagle, Registration,
    local_index::{EditLock, LocalIndex, LocalSnapshot},
};
use crate::resource_records::batch::{self, ItemStatus, LocalSources, Operation, Report, Request};
use crate::resource_records::eagle::http::AddError;
pub(super) use claims::has_unsettled_imports;
use serde_json::{Value, json};
use std::{
    cell::{Ref, RefCell},
    path::Path,
};

pub(in crate::resource_records) fn preview_local(
    index: &LocalIndex,
    request: &Request,
    file: &Path,
) -> Result<Value, String> {
    check_target(index, request)?;
    if request.operations().len() != 1 {
        return Err("a bound plan covers exactly one operation".into());
    }
    let sources = batch::local_sources(request, file, index.library_path(), None)?;
    let operations = operations(request, &sources)?;
    let snapshot = index.require()?;
    index.check_high_water(&snapshot.manifest)?;
    check_root(request, &snapshot)?;
    let input = BatchInput {
        index,
        request,
        expected: None,
        operations: &operations,
        sources: &sources,
    };
    let plan = Candidate::build(&input, &snapshot, &Claims::default(), false)
        .map_err(|failure| failure.reason)?;
    let step = &plan.steps[0];
    Ok(
        json!({"status":"previewed","libraryId":index.library_id(),"revision":snapshot.projection.revision,
        "planDigest":step.plan_digest,"replayed":step.replayed,"summary":step.summary,
        "bodyViolations":LocalIndex::body_violations(&snapshot.manifest),
        "candidateBodyViolations":LocalIndex::body_violations(&plan.manifest)}),
    )
}

pub(in crate::resource_records) fn apply_local(
    index: &LocalIndex,
    request: &Request,
    file: &Path,
    expected: Option<&str>,
    open: impl FnOnce() -> Result<Eagle, String>,
) -> Result<Report, String> {
    let media = LazyMedia {
        open: RefCell::new(Some(open)),
        bound: Default::default(),
    };
    apply(index, request, file, expected, &media)
}

trait Media {
    fn discover(&self, reg: &Registration, pending: bool) -> Result<Option<String>, String>;
    fn import(&self, reg: &Registration) -> Result<String, AddError>;
    fn verify(&self, facts: &[(String, String)]) -> Result<(), String>;
    fn verify_confirmed(&self, id: &str, reg: &Registration) -> Result<(), String>;
    fn verify_existing(&self, binding: &plan::IndexedRegistration) -> Result<(), String>;
}

struct LazyMedia<F> {
    open: RefCell<Option<F>>,
    bound: RefCell<Option<Eagle>>,
}

impl<F: FnOnce() -> Result<Eagle, String>> LazyMedia<F> {
    fn connection(&self) -> Result<Ref<'_, Eagle>, String> {
        if self.bound.borrow().is_none() {
            let open = self
                .open
                .borrow_mut()
                .take()
                .ok_or("Eagle media connection failed earlier")?;
            self.bound.replace(Some(open()?));
        }
        Ok(Ref::map(self.bound.borrow(), |eagle| {
            eagle.as_ref().expect("bound")
        }))
    }
}

impl<F: FnOnce() -> Result<Eagle, String>> Media for LazyMedia<F> {
    fn discover(&self, reg: &Registration, pending: bool) -> Result<Option<String>, String> {
        self.connection()?
            .reusable_object(reg, &[], pending)
            .map_err(|e| e.to_string())
    }

    fn import(&self, reg: &Registration) -> Result<String, AddError> {
        self.connection()
            .map_err(AddError::NotSent)?
            .import_local_object(reg)
    }

    fn verify(&self, facts: &[(String, String)]) -> Result<(), String> {
        let eagle = self.connection()?;
        for (id, digest) in facts {
            eagle.verified_object(id, digest)?;
        }
        Ok(())
    }

    fn verify_confirmed(&self, id: &str, reg: &Registration) -> Result<(), String> {
        self.connection()?.verify_import_receipt(id, reg)
    }

    fn verify_existing(&self, binding: &plan::IndexedRegistration) -> Result<(), String> {
        self.connection()?.verify_indexed_object(
            &binding.id,
            binding.filename.as_deref(),
            &binding.registration,
        )
    }
}

#[derive(Debug)]
struct Failure {
    position: usize,
    reason: String,
}

struct BatchInput<'a> {
    index: &'a LocalIndex,
    request: &'a Request,
    expected: Option<&'a str>,
    operations: &'a [Operation],
    sources: &'a LocalSources,
}

impl Failure {
    fn batch(reason: String) -> Self {
        Self {
            position: 0,
            reason,
        }
    }
}

fn apply(
    index: &LocalIndex,
    request: &Request,
    file: &Path,
    expected: Option<&str>,
    media: &impl Media,
) -> Result<Report, String> {
    check_target(index, request)?;
    request.check_apply_mode(expected)?;
    let sources = batch::local_sources(
        request,
        file,
        index.library_path(),
        Some(index.stage_root()),
    )?;
    let operations = operations(request, &sources)?;
    let mut report = Report::local(request);
    let mut claims = Claims::default();
    let input = BatchInput {
        index,
        request,
        expected,
        operations: &operations,
        sources: &sources,
    };
    match input.run(media, &mut claims) {
        Ok((revision, candidate)) => record_saved(&mut report, &claims, &revision, candidate),
        Err(failure) => record_stopped(&mut report, &claims, operations.len(), failure),
    }
    Ok(report)
}

fn record_saved(report: &mut Report, claims: &Claims, revision: &str, candidate: Candidate) {
    for (i, step) in candidate.steps.into_iter().enumerate() {
        let mut evidence = claims.evidence(i);
        if let Some(import) = step.replayed_import.and_then(|v| v.as_object().cloned()) {
            evidence["importStatus"] = json!("confirmed");
            evidence
                .as_object_mut()
                .expect("receipt evidence is an object")
                .extend(import);
            evidence["originalVerified"] = json!(false);
        }
        evidence["revision"] = json!(revision);
        evidence["localCommitted"] = json!(true);
        evidence["result"] = step.summary;
        evidence["replayed"] = json!(step.replayed);
        report.record(i, ItemStatus::Applied, None, Some(evidence));
    }
    report.local_applied();
}

fn record_stopped(report: &mut Report, claims: &Claims, count: usize, failure: Failure) {
    for i in 0..count {
        let evidence = claims.evidence(i);
        match evidence["importStatus"].as_str() {
            Some("confirmed") => report.record(
                i,
                ItemStatus::NotApplied,
                Some(format!(
                    "Eagle import ID known; local index not committed: {}",
                    failure.reason
                )),
                Some(evidence),
            ),
            Some("unknown") => report.record(
                i,
                ItemStatus::Unknown,
                Some(format!(
                    "Eagle import unknown; local index not committed: {}",
                    failure.reason
                )),
                Some(evidence),
            ),
            _ if i == failure.position => report.record(
                i,
                ItemStatus::NotApplied,
                Some(failure.reason.clone()),
                None,
            ),
            _ => {}
        }
    }
    report.stop(failure.reason);
}

fn check_target(index: &LocalIndex, request: &Request) -> Result<(), String> {
    if index.library_id() != request.library_id() {
        return Err("Eagle WRONG_LIBRARY: request and local index binding differ".into());
    }
    Ok(())
}

fn operations(request: &Request, sources: &LocalSources) -> Result<Vec<Operation>, String> {
    let hashes = (0..request.operations().len())
        .map(|i| sources.get(i).map(|source| source.sha256.as_str()))
        .collect::<Vec<_>>();
    request.execution_operations(&hashes)
}

fn check_root(request: &Request, snapshot: &LocalSnapshot) -> Result<(), String> {
    if request
        .expected_index_sha256()
        .is_some_and(|expected| expected != snapshot.projection.revision)
    {
        return Err(format!(
            "Eagle STALE_INDEX: expected_index_sha256 does not match local main JSON revision {}",
            snapshot.projection.revision
        ));
    }
    Ok(())
}

impl BatchInput<'_> {
    fn plan(
        &self,
        lock: &EditLock<'_>,
        claims: &Claims,
    ) -> Result<(LocalSnapshot, Candidate), Failure> {
        let base = lock.require().map_err(Failure::batch)?;
        check_root(self.request, &base).map_err(Failure::batch)?;
        let candidate = Candidate::build(self, &base, claims, true)?;
        candidate
            .check_expected(self.expected)
            .map_err(Failure::batch)?;
        Ok((base, candidate))
    }

    fn run(&self, media: &impl Media, claims: &mut Claims) -> Result<(String, Candidate), Failure> {
        let lock = self.index.edit().map_err(Failure::batch)?;
        let (base, first) = self.plan(&lock, claims)?;
        if !first.needs_media() {
            return commit(lock, base, first);
        }
        claims.acquire(self.index, &first)?;
        let Candidate { steps, manifest } = first;
        drop(lock);
        drop((base, manifest));
        let effects = claims.perform(&steps, media);
        let lock = reacquire(self.index, effects)?;
        let (base, final_plan) = self.plan(&lock, claims)?;
        final_plan
            .check_media_facts(&steps)
            .map_err(Failure::batch)?;
        commit(lock, base, final_plan)
    }
}

fn reacquire(index: &LocalIndex, effects: Result<(), Failure>) -> Result<EditLock<'_>, Failure> {
    match (index.edit(), effects) {
        (Ok(lock), Ok(())) => Ok(lock),
        (Ok(_), Err(failure)) => Err(failure),
        (Err(reason), Ok(())) => Err(Failure::batch(reason)),
        (Err(reason), Err(mut failure)) => {
            failure.reason = format!(
                "{}; could not reacquire the local edit lock: {reason}",
                failure.reason
            );
            Err(failure)
        }
    }
}

fn commit(
    lock: EditLock<'_>,
    base: LocalSnapshot,
    candidate: Candidate,
) -> Result<(String, Candidate), Failure> {
    let revision = if base.manifest == candidate.manifest {
        base.projection.revision
    } else {
        lock.write(&candidate.manifest)
            .map_err(Failure::batch)?
            .projection
            .revision
    };
    Ok((revision, candidate))
}
