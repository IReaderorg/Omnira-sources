//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/hayalistic (Apache-2.0).
const SITE: &str = "https://hayalistic.online";
const ORIGINS: &[&str] = &["https://hayalistic.online"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Hayalistic";
const ID: &str = "org.omnira.tr.hayalistic";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hayalistic · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next.rs"]
pub mod next;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
