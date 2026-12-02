use super::{
    IndexAccess, add_adapter, args::Args, library_path, markdown, open_eagle, resources_dir,
    storage,
};
use serde_json::{Value, json};

pub(super) fn run(a: &Args) -> Result<Value, String> {
    let action = a.positionals[0].as_str();
    let mut result = index(a, action)?;
    add_adapter(&mut result, a);
    result["action"] = json!(action);
    Ok(result)
}

fn index(a: &Args, action: &str) -> Result<Value, String> {
    let path = library_path(a)?;
    let dir = resources_dir(a);
    match action {
        "check-index" => markdown::check(&path, dir),
        "rebuild-index" => storage::sync(&path, dir),
        "initialize-index" => {
            open_eagle(a, &path, IndexAccess::Maintenance)?.initialize_current_index(a.apply)
        }
        "migrate-index" => open_eagle(a, &path, IndexAccess::Maintenance)?
            .migrate_fixed_index(&a.positionals[1], a.apply),
        "sync-name" => open_eagle(a, &path, IndexAccess::Current)?.sync_name(&a.positionals[1]),
        _ => Err("unsupported maintenance action".into()),
    }
}
