//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/keikomik (Apache-2.0).
const SITE: &str = "https://keikomik.net";
const ORIGINS: &[&str] = &["https://keikomik.net"];
const LANGUAGE: &str = "id";
const NAME: &str = "Keikomik";
const ID: &str = "org.omnira.id.keikomik";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Keikomik · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/next_props.rs"]
mod next;
#[path = "../../../../../templates/mihon_regional/numbered.rs"]
pub mod numbered;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
