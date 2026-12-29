//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/it/hastateam and lib-multisrc/pizzareader (Apache-2.0).
const SITE: &str = "https://reader.hastateam.com";
const ORIGINS: &[&str] = &["https://reader.hastateam.com"];
const LANGUAGE: &str = "it";
const NAME: &str = "Hasta Team";
const ID: &str = "org.omnira.it.hastateam";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Hasta Team · it manga";
const MATURE: bool = false;
const LATEST: bool = true;
const FORCE_HTTPS: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_pizzareader/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
