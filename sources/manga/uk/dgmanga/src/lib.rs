//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/uk/dgmanga (Apache-2.0).
const SITE: &str = "https://dgmanga.app";
const ORIGINS: &[&str] = &["https://dgmanga.app"];
const LANGUAGE: &str = "uk";
const NAME: &str = "DGManga";
const ID: &str = "org.omnira.uk.dgmanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "DGManga · uk manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
