//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/mangatepesi (Apache-2.0).
const SITE: &str = "https://mangatepesi.com";
const ORIGINS: &[&str] = &["https://mangatepesi.com", "https://api.mangatepesi.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Manga Tepesi";
const ID: &str = "org.omnira.tr.mangatepesi";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Tepesi · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
