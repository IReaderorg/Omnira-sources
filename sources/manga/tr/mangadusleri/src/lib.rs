//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/tr/mangadusleri (Apache-2.0).
const SITE: &str = "https://mangadusleri.mom";
const ORIGINS: &[&str] = &["https://mangadusleri.mom"];
const LANGUAGE: &str = "tr";
const NAME: &str = "Mangadusleri";
const ID: &str = "org.omnira.tr.mangadusleri";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Mangadusleri · tr manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/cards.rs"]
mod cards;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
