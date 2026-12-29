//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/wurmz (Apache-2.0).
const SITE: &str = "https://wurmz.net";
const ORIGINS: &[&str] = &["https://wurmz.net"];
const LANGUAGE: &str = "id";
const NAME: &str = "Wurmz";
const ID: &str = "org.omnira.id.wurmz";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Wurmz · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next.rs"]
pub mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
