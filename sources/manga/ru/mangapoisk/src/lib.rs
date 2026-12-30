//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/mangapoisk (Apache-2.0).
const SITE: &str = "https://mangapoisk.dev";
const ORIGINS: &[&str] = &["https://mangapoisk.dev"];
const LANGUAGE: &str = "ru";
const NAME: &str = "MangaPoisk";
const ID: &str = "org.omnira.ru.mangapoisk";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaPoisk · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_ru_catalog.rs"]
mod links;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
