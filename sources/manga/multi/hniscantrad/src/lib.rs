//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/all/hniscantrad and lib-multisrc/pizzareader (Apache-2.0).
const SITE: &str = "https://hni-scantrad.net";
const ORIGINS: &[&str] = &["https://hni-scantrad.net"];
const LANGUAGE: &str = "multi";
const NAME: &str = "HNI-Scantrad";
const ID: &str = "org.omnira.multi.hniscantrad";
const KIND: &str = "manga";
const DESCRIPTION: &str = "HNI-Scantrad · multi manga";
const MATURE: bool = false;
const LATEST: bool = true;
const FORCE_HTTPS: bool = false;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_pizzareader/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
