//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/pt/fliptru (Apache-2.0).
const SITE: &str = "https://fliptru.com.br";
const ORIGINS: &[&str] = &["https://fliptru.com.br"];
const LANGUAGE: &str = "pt-BR";
const NAME: &str = "Fliptru";
const ID: &str = "org.omnira.pt.fliptru";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Fliptru · pt manhwa";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
