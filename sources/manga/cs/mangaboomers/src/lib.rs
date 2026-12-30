//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/cs/mangaboomers (Apache-2.0).
const SITE: &str = "https://manga-boomers.cz";
const ORIGINS: &[&str] = &["https://manga-boomers.cz"];
const LANGUAGE: &str = "cs";
const NAME: &str = "Manga Boomers";
const ID: &str = "org.omnira.cs.mangaboomers";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Manga Boomers · cs manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::MangaBoomers>);
