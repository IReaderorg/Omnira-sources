//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/merlinshoujo (Apache-2.0).
const SITE: &str = "https://merlinshoujo.com";
const ORIGINS: &[&str] = &["https://merlinshoujo.com"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Merlin Shoujo";
const ID: &str = "org.omnira.tr.merlinshoujo";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Merlin Shoujo · tr manga";
const MATURE: bool = false;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
