//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/it/tuttoanimemanga and lib-multisrc/pizzareader (Apache-2.0).
const SITE: &str = "https://tuttoanimemanga.net";
const ORIGINS: &[&str] = &["https://tuttoanimemanga.net"];
const LANGUAGE: &str = "it";
const NAME: &str = "TuttoAnimeManga";
const ID: &str = "org.omnira.it.tuttoanimemanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "TuttoAnimeManga · it manga";
const MATURE: bool = false;
const LATEST: bool = true;
const FORCE_HTTPS: bool = false;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
#[path = "../../../../../templates/mihon_pizzareader/provider.rs"]
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
