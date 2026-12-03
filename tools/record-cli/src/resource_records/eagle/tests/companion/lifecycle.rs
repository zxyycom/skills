use super::{Path, plugin_fixture};

#[test]
fn fixed_index_plugin_manifests_provide_panel_search_fields() {
    #[derive(serde::Deserialize)]
    struct SearchFields {
        name: String,
        keywords: Vec<String>,
    }

    for plugin in ["eagle-fixed-index-service", "eagle-fixed-index-trial"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(plugin)
            .join("manifest.json");
        let file = std::fs::File::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let fields: SearchFields =
            serde_json::from_reader(file).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            !fields.name.trim().is_empty()
                || fields.keywords.iter().any(|word| !word.trim().is_empty()),
            "{plugin}: empty panel search text"
        );
    }
}

#[test]
fn companion_plugin_keeps_one_watcher_and_surfaces_watcher_failure() {
    plugin_fixture("eagle-plugin-lifecycle.test.cjs", "companion lifecycle");
}

#[test]
fn trial_plugin_prevents_concurrent_submit_and_reports_missing_receipt_after_sdk() {
    plugin_fixture("eagle-plugin-lifecycle.test.cjs", "trial lifecycle");
}

#[test]
fn replacement_plugin_reports_http_boundary_and_sdk_uncertainty() {
    plugin_fixture(
        "eagle-replace-service.test.cjs",
        "loopback replacement preserves boundaries and reports SDK uncertainty",
    );
}
