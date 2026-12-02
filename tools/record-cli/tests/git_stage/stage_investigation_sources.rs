use super::*;
use stage_investigation_fixture::{Report, report_index};

fn source_doc(id: &str, title: &str) -> String {
    format!(
        "---\ntitle: \"{title}\"\nid: \"{id}\"\nformedAt: \"2024-02-29T00:00:00Z\"\nquestion: \"Question\"\ntags:\n  - \"tag\"\nrelations: []\n---\n\n## 形成时背景\n背景\n## 调查目的\n目的\n## 调查范围与依据\n依据\n## 调查结果与边界\n结果\n"
    )
}

fn source_index(records: &[(&str, &str, &str, &str)]) -> Vec<u8> {
    let reports: Vec<_> = records
        .iter()
        .map(|&(id, path, title, markdown)| Report {
            id,
            path,
            title,
            markdown,
            resources: &[],
        })
        .collect();
    report_index(&reports)
}

#[path = "stage_investigation_sources/resource_safety.rs"]
mod resource_safety;
#[path = "stage_investigation_sources/resource_scope.rs"]
mod resource_scope;
#[path = "stage_investigation_sources/source_path.rs"]
mod source_path;
