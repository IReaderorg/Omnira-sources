//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/mangitto (Apache-2.0).
const SITE: &str = "https://mangtto.com";
const ORIGINS: &[&str] = &["https://mangtto.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Mangitto";
const ID: &str = "org.omnira.tr.mangitto";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangitto · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
