//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/uk/honeymanga (Apache-2.0).
const SITE: &str = "https://honey-manga.com.ua";
const ORIGINS: &[&str] = &[
    "https://honey-manga.com.ua",
    "https://data.api.honey-manga.com.ua",
    "https://search.api.honey-manga.com.ua",
    "https://hmvolumestorage.b-cdn.net",
];
const LANGUAGE: &str = "uk";
const NAME: &str = "HoneyManga";
const ID: &str = "org.omnira.uk.honeymanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "HoneyManga · uk manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Preferences>);
