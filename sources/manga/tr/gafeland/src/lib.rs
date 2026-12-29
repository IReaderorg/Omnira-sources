//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/gafeland (Apache-2.0).
const SITE: &str = "https://gafeland.com";
const ORIGINS: &[&str] = &["https://gafeland.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "gafeland";
const ID: &str = "org.omnira.tr.gafeland";
const KIND: &str = "manga";
const DESCRIPTION: &str = "gafeland · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
