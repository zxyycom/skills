//! The fixture implements only Eagle's observed public requests and receipts.
//! It never connects to the running plugin or mutates a real library.

use super::*;
#[cfg(feature = "eagle-maintenance-trial")]
use crate::resource_records::batch::Source;
use crate::resource_records::{
    batch::{Operation, WriteAdapter},
    cli::query_probe,
    projection::ReadAdapter,
};
mod companion;
mod current;
mod fixture;
pub(super) mod loopback;
mod member_edges;
mod migrated_pack;
mod migration;
mod query;
mod titles;
use fixture::Fixture;

fn show_probe(eagle: &Eagle, query: &str) -> Result<Value, String> {
    eagle_query_probe(eagle, &["show", &format!("--query={query}")])
}

fn eagle_query_probe(eagle: &Eagle, arguments: &[&str]) -> Result<Value, String> {
    query_probe(eagle, &eagle.library, arguments)
}

#[cfg(feature = "eagle-maintenance-trial")]
fn registration() -> Operation {
    serde_json::from_value(json!({"action":"register","ref":"R@v1","source":"unique-file-name.png","metadata":{"title":"Source image","tags":["source-tag"]}})).unwrap()
}
