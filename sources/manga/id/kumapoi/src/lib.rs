//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/kumapoi (Apache-2.0).
const SITE: &str = "https://kumapoi.cc";
const ORIGINS: &[&str] = &["https://kumapoi.cc"];
const LANGUAGE: &str = "id";
const NAME: &str = "KumaPoi";
const ID: &str = "org.omnira.id.kumapoi";
const KIND: &str = "manga";
const DESCRIPTION: &str = "KumaPoi · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
const TRAILING_SLASH: bool = true;
#[path = "../../../../../templates/mihon_regional/bootstrap.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
