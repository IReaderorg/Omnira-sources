//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/unicomics (Apache-2.0).
const SITE: &str = "https://unicomics.ru";
const ORIGINS: &[&str] = &["https://unicomics.ru"];
const LANGUAGE: &str = "ru";
const NAME: &str = "UniComics";
const ID: &str = "org.omnira.ru.unicomics";
const KIND: &str = "manga";
const DESCRIPTION: &str = "UniComics · ru manga";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
