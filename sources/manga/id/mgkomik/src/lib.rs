//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/mgkomik (Apache-2.0).
const SITE: &str = "https://one.mgkomik.to";
const ORIGINS: &[&str] = &["https://one.mgkomik.to"];
const LANGUAGE: &str = "id";
const NAME: &str = "MG Komik";
const ID: &str = "org.omnira.id.mgkomik";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MG Komik · id manga";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
