//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/ikiru (Apache-2.0).
const SITE: &str = "https://v1.ikiru.ws";
const ORIGINS: &[&str] = &["https://v1.ikiru.ws"];
const LANGUAGE: &str = "id";
const NAME: &str = "Ikiru";
const ID: &str = "org.omnira.id.ikiru";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ikiru · id manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/numbered.rs"]
pub mod numbered;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
