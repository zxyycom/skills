use super::{
    Output,
    args::{HELP, is_command, parse_args},
    run,
};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    io::{self, Write},
};

fn fail(command: &str, message: &str, status: i32) -> Value {
    let (code, recovery) = if status == 2 {
        ("invalid-arguments", "查看 resource-records --help")
    } else if message.starts_with("Eagle INDEX_REQUIRED") {
        (
            "index-required",
            "请库维护方核对并绑定固定索引 ID；普通模式下 maintenance initialize-index 仅检查",
        )
    } else if message.starts_with("Eagle WRONG_LIBRARY") || message.contains("library identity") {
        (
            "wrong-library",
            "核对显式库路径、库身份与活动库；不要继续写入",
        )
    } else {
        let recovery = match command {
            "batch" => "检查请求与绑定，查询库的当前状态；不要盲目重放",
            "fetch" => "核对确切版本、原件和缓存；不会覆盖已有副本",
            "maintenance" => "核对目标和索引；写入结果不明时检查条目，不要盲目重试",
            _ => "核对目标和索引；不要用查询错误推断库已修改",
        };
        ("resource-error", recovery)
    };
    json!({"code":code,"message":message,"recovery":recovery})
}

fn output(text: &str, recover: Option<&str>) -> bool {
    if let Err(error) = writeln!(io::stdout().lock(), "{text}") {
        let state = recover.unwrap_or("output unavailable");
        let _ = writeln!(io::stderr().lock(), "{state}: {error}");
        false
    } else {
        true
    }
}

fn is_help(args: &[OsString]) -> bool {
    if args.is_empty()
        || matches!(
            args.first().and_then(|arg| arg.to_str()),
            Some("help" | "--help" | "-h")
        )
    {
        return true;
    }
    args.len() == 2
        && args[0].to_str().is_some_and(is_command)
        && matches!(args[1].to_str(), Some("--help" | "-h"))
}
fn status_output(text: &str) -> i32 {
    if output(text, None) { 0 } else { 1 }
}
fn report_error(command: &str, message: String, json_mode: bool, code: i32) -> i32 {
    let error = fail(command, &message, code);
    if json_mode {
        let text = json!({"version":1,"command":command,"ok":false,"error":error,"diagnostics":[]})
            .to_string();
        if !output(&text, None) {
            let _ = writeln!(io::stderr().lock(), "{}", error["message"]);
            return 1;
        }
    } else {
        let _ = writeln!(io::stderr().lock(), "{}", error["message"]);
    }
    code
}
fn execute(a: super::args::Args) -> i32 {
    let (result, ok) = match run(&a) {
        Ok(Output::Text(text)) => return status_output(&text),
        Ok(Output::Json(result)) => (result, true),
        Ok(Output::BatchStopped(result)) => (result, false),
        Err(e) => return report_error(&a.command, e, a.json, 1),
    };
    let text = if a.json {
        encode_result(&a.command, result, ok)
    } else {
        match serde_json::to_string_pretty(&result) {
            Ok(text) => text,
            Err(error) => return report_error(&a.command, error.to_string(), false, 1),
        }
    };
    if output(&text, output_recovery(&a)) && ok {
        0
    } else {
        1
    }
}

fn output_recovery(a: &super::args::Args) -> Option<&'static str> {
    match (a.command.as_str(), a.apply) {
        ("maintenance", false) if a.positionals.first().is_some_and(|s| s == "sync-name") => {
            Some("item name may have been updated; check it before retrying")
        }
        ("maintenance", true) => {
            Some("index may have been committed or unchanged; use maintenance to check")
        }
        ("batch", true) => Some(
            "batch may have changed the library; check current library state before retry; do not replay blindly",
        ),
        _ => None,
    }
}

fn encode_result(command: &str, result: Value, ok: bool) -> String {
    let mut envelope =
        json!({"version":1,"command":command,"ok":ok,"result":result,"diagnostics":[]});
    if !ok {
        envelope["error"] = json!({
            "code":"batch-stopped",
            "message":"batch stopped; consult per-operation observations",
            "recovery":"按需保留原请求和逐项结果；先查库核实，不要盲目重放"
        });
    }
    envelope.to_string()
}
pub fn main_entry() -> i32 {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if is_help(&args) {
        return status_output(HELP);
    }
    if args == ["--version"] {
        return status_output(&format!("resource-records {}", env!("CARGO_PKG_VERSION")));
    }
    match parse_args(args) {
        Ok(a) => execute(a),
        Err(e) => report_error(&e.command, e.message, e.json, 2),
    }
}
