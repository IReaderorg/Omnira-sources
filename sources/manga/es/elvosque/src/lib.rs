//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/es/elvosque (Apache-2.0).
const SITE: &str = "https://elvosque.es";
const ORIGINS: &[&str] = &["https://elvosque.es"];
const LANGUAGE: &str = "es";
const NAME: &str = "El Vosque";
const ID: &str = "org.omnira.es.elvosque";
const KIND: &str = "manga";
const DESCRIPTION: &str = "El Vosque · es manga";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
