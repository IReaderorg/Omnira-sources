//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/bacami (Apache-2.0).
const SITE: &str = "https://v1.bacami.site";
const ORIGINS: &[&str] = &["https://v1.bacami.site"];
const LANGUAGE: &str = "id";
const NAME: &str = "Bacami";
const ID: &str = "org.omnira.id.bacami";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Bacami · id manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
