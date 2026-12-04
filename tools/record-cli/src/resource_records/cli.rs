use super::{
    batch,
    eagle::write::{
        apply_local,
        local_index::{LocalIndex, LocalRead},
        preview_local, replica,
    },
    eagle::{Eagle, IndexAccess},
    markdown_write::MarkdownWrite,
    model,
    projection::ReadAdapter,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
mod args;
mod entry;
pub(super) mod fetch;
mod maintenance;
mod markdown;
mod render;
mod show;
pub(super) mod storage;
mod trace;
use args::{Args, SyncRead};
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
        "sync" | "restore" => explicit_index_replica(a),
        "show" | "trace" | "fetch" => read(a),
        _ => Err("unsupported command".into()),
    }
}

fn read(a: &Args) -> Result<Output, String> {
    if a.eagle {
        let index = bind_local_index(a)?;
        let adapter = LocalRead::new(&index, a.command == "fetch");
        query(a, &adapter, None, index.library_path())
    } else {
        let path = library_path(a)?;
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
            fetch::CacheTarget {
                directory: Path::new(a.cache.as_deref().ok_or("missing cache directory")?),
                library: library_dir,
                eagle: a.eagle,
            },
        )
        .map(Output::Json),
        _ => Err("unsupported query".into()),
    }
}

fn run_batch(a: &Args) -> Result<Output, String> {
    let file = Path::new(a.request.as_deref().ok_or("missing batch request file")?);
    let request = read_request(a, file)?;
    if !a.apply && !a.preview {
        return precheck_request(a, file, &request);
    }
    if a.apply {
        request.check_apply_mode(a.expect_plan.as_deref())?;
    }
    bound_request(a, file, &request)
}

fn precheck_request(a: &Args, file: &Path, request: &batch::Request) -> Result<Output, String> {
    let library = eagle_request_library(a)?;
    let snapshot = (a.eagle && a.index_path.is_some())
        .then(|| bind_local_index(a)?.require())
        .transpose()?;
    let mut result = serde_json::to_value(request.precheck(file, library.as_deref())?)
        .map_err(|e| e.to_string())?;
    if let Some(snapshot) = snapshot {
        result["revision"] = json!(snapshot.projection.revision);
        result["bodyViolations"] = json!(LocalIndex::body_violations(&snapshot.manifest));
    }
    Ok(Output::Json(result))
}

fn eagle_request_library(a: &Args) -> Result<Option<PathBuf>, String> {
    if !a.eagle {
        return Ok(None);
    }
    a.library
        .as_deref()
        .map(Path::new)
        .map(super::eagle::library_binding)
        .transpose()
}

fn read_request(a: &Args, file: &Path) -> Result<batch::Request, String> {
    let text = crate::request_yaml::read(file).map_err(|error| error.to_string())?;
    let request = if a.eagle {
        if a.apply || a.preview {
            let _ = required_local_path(a)?;
        }
        let library = eagle_request_library(a)?;
        batch::Request::parse_eagle(&text, file, library.as_deref())?
    } else {
        batch::Request::parse(&text)?
    };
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
    if a.eagle {
        let index = bind_local_index(a)?;
        if a.preview {
            let mut result = preview_local(&index, request, file)?;
            add_adapter(&mut result, a);
            return Ok(Output::Json(result));
        }
        let report = apply_local(&index, request, file, a.expect_plan.as_deref(), || {
            index.open_media()
        })?;
        let mut result = serde_json::to_value(&report).map_err(|e| e.to_string())?;
        add_adapter(&mut result, a);
        Ok(if report.is_applied() {
            Output::Json(result)
        } else {
            Output::BatchStopped(result)
        })
    } else {
        let target = bind_batch_target(a)?;
        let mut adapter = MarkdownWrite::new(
            target.library_path.clone(),
            resources_dir(a).into(),
            target.library_id.clone(),
        );
        execute_bound(a, file, request, &target, &mut adapter)
    }
}

fn bind_local_index(a: &Args) -> Result<LocalIndex, String> {
    let path = required_local_path(a)?;
    let library = a.library.as_deref().ok_or("missing Eagle library path")?;
    LocalIndex::bind(
        Path::new(library),
        a.library_id.as_deref().ok_or("missing Eagle library ID")?,
        path,
    )
}

fn required_local_path(a: &Args) -> Result<&Path, String> {
    a.index_path.as_deref().map(Path::new).ok_or_else(|| {
        "Eagle INDEX_REQUIRED: --index-path must explicitly bind the library-external main JSON"
            .into()
    })
}

fn explicit_index_replica(a: &Args) -> Result<Output, String> {
    let index = bind_local_index(a)?;
    let report = match (a.command.as_str(), a.sync_read) {
        ("sync", Some(read)) => replica::confirm(&index, matches!(read, SyncRead::Display)),
        ("sync", None) => replica::sync(&index, a.expected_target_sha256.as_deref()),
        _ => replica::restore(&index),
    }?;
    let result = serde_json::to_value(&report).map_err(|e| e.to_string())?;
    Ok(if report.succeeded() {
        Output::Json(result)
    } else {
        Output::BatchStopped(result)
    })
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
    if a.eagle {
        return super::eagle::library_binding(path);
    }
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
