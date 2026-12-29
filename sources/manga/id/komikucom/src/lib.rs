//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/komikucom (Apache-2.0).
const SITE: &str = "https://01.komiku.asia";
const ORIGINS: &[&str] = &["https://01.komiku.asia"];
const LANGUAGE: &str = "id";
const NAME: &str = "Komiku.com";
const ID: &str = "org.omnira.id.komikucom";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Komiku.com · id manga";
const MATURE: bool = false;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
