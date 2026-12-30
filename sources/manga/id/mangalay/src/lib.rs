//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/id/mangalay (Apache-2.0).
const SITE: &str = "https://mangalay.blogspot.com";
const ORIGINS: &[&str] = &[SITE];
const LANGUAGE: &str = "id";
const NAME: &str = "Mangalay";
const ID: &str = "org.omnira.id.mangalay";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangalay · id manga";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
