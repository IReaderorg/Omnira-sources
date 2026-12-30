//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/mangabuff (Apache-2.0).
const SITE: &str = "https://mangabuff.ru";
const ORIGINS: &[&str] = &["https://mangabuff.ru"];
const LANGUAGE: &str = "ru";
const NAME: &str = "MangaBuff";
const ID: &str = "org.omnira.ru.mangabuff";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaBuff · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_ru_catalog.rs"]
mod links;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
