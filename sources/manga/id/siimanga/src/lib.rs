//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/siimanga (Apache-2.0).
const SITE: &str = "https://siikomik.com";
const ORIGINS: &[&str] = &["https://siikomik.com"];
const LANGUAGE: &str = "id";
const NAME: &str = "Siikomik";
const ID: &str = "org.omnira.id.siimanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Siikomik · id manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
