use super::{
    batch,
    eagle::{Eagle, IndexAccess},
    markdown_write::MarkdownWrite,
    model,
    projection::ReadAdapter,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
mod args;
mod entry;
mod fetch;
mod maintenance;
mod markdown;
mod render;
mod show;
pub(super) mod storage;
mod trace;
use args::Args;
pub use entry::main_entry;

enum Output {
    Text(String),
    Json(Value),
    BatchStopped(Value),
}

struct ListPage<'a> {
    records: Vec<&'a model::Entry>,
    total: usize,
    offset: usize,
    limit: usize,
    freshness: &'static str,
}

#[derive(Clone, Copy)]
struct PageWindow {
    total: usize,
    offset: usize,
    limit: usize,
}

fn run(a: &Args) -> Result<Output, String> {
    match a.command.as_str() {
        "batch" => run_batch(a),
        "maintenance" => maintenance::run(a).map(Output::Json),
        "show" | "trace" | "fetch" => read(a),
        _ => Err("unsupported command".into()),
    }
}

fn read(a: &Args) -> Result<Output, String> {
    let path = library_path(a)?;
    if a.eagle {
        let adapter = open_eagle(a, &path, IndexAccess::Current)?;
        query(a, &adapter, None, &path)
    } else {
        let adapter = markdown::Markdown::open(&path, resources_dir(a), a.library_id.as_deref())?;
        let library_dir = adapter.records_dir()?;
        query(a, &adapter, Some(&adapter), &library_dir)
    }
}

fn query(
    a: &Args,
    adapter: &dyn ReadAdapter,
    markdown: Option<&markdown::Markdown>,
    library_dir: &Path,
) -> Result<Output, String> {
    let snapshot = adapter.current()?;
    if a.library_id
        .as_ref()
        .is_some_and(|id| id != &snapshot.library_id)
    {
        return Err("current index library identity does not match the requested library".into());
    }
    let mut result = read_result(a, adapter, &snapshot, markdown, library_dir)?;
    if let Output::Json(value) = &mut result {
        add_adapter(value, a);
        value["libraryId"] = json!(snapshot.library_id);
        value["revision"] = json!(snapshot.revision);
    }
    Ok(result)
}

fn read_result(
    a: &Args,
    adapter: &dyn ReadAdapter,
    snapshot: &super::projection::Snapshot,
    markdown: Option<&markdown::Markdown>,
    library_dir: &Path,
) -> Result<Output, String> {
    match a.command.as_str() {
        "show" => show::run(a, adapter, snapshot, markdown),
        "trace" => trace::run(a, snapshot).map(Output::Json),
        "fetch" => fetch::run(
            adapter,
            snapshot,
            &a.positionals[0],
            Path::new(a.cache.as_deref().ok_or("missing cache directory")?),
            library_dir,
        )
        .map(Output::Json),
        _ => Err("unsupported query".into()),
    }
}

fn run_batch(a: &Args) -> Result<Output, String> {
    let file = Path::new(a.request.as_deref().ok_or("missing batch request file")?);
    let request = read_request(a, file)?;
    if !a.apply && !a.preview {
        return serde_json::to_value(request.preview(file)?)
            .map(Output::Json)
            .map_err(|e| e.to_string());
    }
    if a.apply {
        request.check_apply_mode(a.expect_plan.as_deref())?;
    }
    bound_request(a, file, &request)
}

fn read_request(a: &Args, file: &Path) -> Result<batch::Request, String> {
    storage::require_regular_file(file)?;
    let path_error = |e| format!("{}: {e}", file.display());
    let mut bytes = Vec::new();
    fs::File::open(file)
        .map_err(path_error)?
        .take(batch::MAX_REQUEST_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(path_error)?;
    if bytes.len() > batch::MAX_REQUEST_BYTES {
        return Err(batch::REQUEST_TOO_LARGE.into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "batch request must be valid UTF-8")?;
    let request = batch::Request::parse(&text)?;
    if a.library_id
        .as_deref()
        .is_some_and(|id| id != request.library_id())
    {
        return Err("request libraryId does not match --library-id".into());
    }
    Ok(request)
}

fn bind_batch_target(a: &Args) -> Result<batch::Target, String> {
    let library = library_path(a)?;
    let id = a.library_id.as_deref().ok_or("missing library ID")?;
    Ok(batch::Target {
        library_id: id.into(),
        library_path: library,
    })
}

fn bound_request(a: &Args, file: &Path, request: &batch::Request) -> Result<Output, String> {
    let target = bind_batch_target(a)?;
    if a.eagle {
        let mut adapter = open_eagle(a, &target.library_path, IndexAccess::Current)?;
        execute_bound(a, file, request, &target, &mut adapter)
    } else {
        let mut adapter = MarkdownWrite::new(
            target.library_path.clone(),
            resources_dir(a).into(),
            target.library_id.clone(),
        );
        execute_bound(a, file, request, &target, &mut adapter)
    }
}

fn execute_bound<A: batch::WriteAdapter>(
    a: &Args,
    file: &Path,
    request: &batch::Request,
    target: &batch::Target,
    adapter: &mut A,
) -> Result<Output, String> {
    if a.preview {
        let mut value = batch::preview(request, file, target, adapter)?;
        add_adapter(&mut value, a);
        return Ok(Output::Json(value));
    }
    let report = batch::apply_checked(request, file, target, adapter, a.expect_plan.as_deref())?;
    let mut value = serde_json::to_value(&report).map_err(|e| e.to_string())?;
    add_adapter(&mut value, a);
    Ok(if report.is_applied() {
        Output::Json(value)
    } else {
        Output::BatchStopped(value)
    })
}

fn open_eagle(a: &Args, library: &Path, access: IndexAccess) -> Result<Eagle, String> {
    let index_cache = a
        .index_cache
        .as_deref()
        .map(Path::new)
        .map(fetch::local_path)
        .transpose()?;
    if let Some(dir) = &index_cache {
        ensure_index_cache_is_disjoint(a, dir, library)?;
    }
    let mut eagle = Eagle::open(
        library,
        a.library_id.as_deref().ok_or("missing Eagle library ID")?,
        access,
    )?;
    if let Some(dir) = &index_cache {
        eagle.set_index_cache_dir(dir)?;
    }
    Ok(eagle)
}

fn ensure_index_cache_is_disjoint(
    a: &Args,
    index_cache: &Path,
    library: &Path,
) -> Result<(), String> {
    if fetch::overlaps(index_cache, library) {
        return Err("Eagle index cache must be disjoint from the library".into());
    }
    if let Some(cache) = &a.cache
        && fetch::overlaps(index_cache, &fetch::local_path(Path::new(cache))?)
    {
        return Err("Eagle index cache must be disjoint from the fetch cache".into());
    }
    Ok(())
}

fn library_path(a: &Args) -> Result<PathBuf, String> {
    let path = Path::new(a.library.as_deref().or(a.root.as_deref()).unwrap_or("."));
    let resolved = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !resolved.is_dir() {
        return Err(format!("not a library directory: {}", resolved.display()));
    }
    Ok(resolved)
}

fn resources_dir(a: &Args) -> &str {
    a.dir.as_deref().unwrap_or("resources")
}

fn adapter_name(a: &Args) -> &'static str {
    if a.eagle { "eagle" } else { "markdown" }
}

fn add_adapter(result: &mut Value, a: &Args) {
    result["adapter"] = json!(adapter_name(a));
}

#[cfg(test)]
pub(super) fn query_probe(
    adapter: &dyn ReadAdapter,
    library_dir: &Path,
    arguments: &[&str],
) -> Result<Value, String> {
    let args = args::parse_args(
        [
            "--adapter",
            "eagle",
            "--library",
            ".",
            "--library-id",
            "fixture",
            "--json",
        ]
        .into_iter()
        .chain(arguments.iter().copied())
        .map(Into::into)
        .collect(),
    )
    .map_err(|error| error.message)?;
    match query(&args, adapter, None, library_dir)? {
        Output::Json(result) => Ok(result),
        _ => Err("expected machine query result".into()),
    }
}
