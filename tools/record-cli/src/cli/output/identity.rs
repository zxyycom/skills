use crate::cli::*;

#[derive(Clone, Copy)]
pub(in crate::cli) struct ExecutionContext<'a> {
    pub command: &'a str,
    pub json: bool,
    pub root: &'a crate::source::Root,
}

pub(in crate::cli) fn identity_transaction_body<T>(
    result: &mut crate::transaction::TransactionOutcome<T>,
    index_path: &crate::source::RelativePath,
    is_source: impl Fn(&crate::source::RelativePath) -> bool,
    project: impl FnOnce(T) -> serde_json::Value,
) -> (bool, serde_json::Value) {
    let paths = result
        .written_paths
        .iter()
        .filter(|path| is_source(path))
        .map(|path| path.as_path().to_string_lossy().replace('\\', "/"))
        .collect::<Vec<_>>();
    let index_changed = if result.unknown_paths.contains(index_path) {
        serde_json::Value::Null
    } else {
        (result.committed && result.written_paths.contains(index_path)).into()
    };
    let (verified, mut body) = transaction_body(result, project);
    body["indexPath"] = index_path
        .as_path()
        .to_string_lossy()
        .replace('\\', "/")
        .into();
    body["sourcePaths"] = serde_json::json!(paths);
    body["indexChanged"] = index_changed;
    (verified, body)
}

pub(in crate::cli) fn captured_utc() -> String {
    time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .expect("zero nanoseconds are valid")
        .format(&time::format_description::well_known::Rfc3339)
        .expect("UTC time is RFC3339 representable")
}
