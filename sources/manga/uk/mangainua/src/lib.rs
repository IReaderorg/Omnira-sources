//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/uk/mangainua (Apache-2.0).
const SITE: &str = "https://manga.in.ua";
const ORIGINS: &[&str] = &["https://manga.in.ua"];
const LANGUAGE: &str = "uk";
const NAME: &str = "MANGA/in/UA";
const ID: &str = "org.omnira.uk.mangainua";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MANGA/in/UA · uk manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
