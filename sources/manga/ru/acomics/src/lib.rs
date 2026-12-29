//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/acomics (Apache-2.0).
const SITE: &str = "https://acomics.ru";
const ORIGINS: &[&str] = &["https://acomics.ru"];
const LANGUAGE: &str = "ru";
const NAME: &str = "AComics";
const ID: &str = "org.omnira.ru.acomics";
const KIND: &str = "manga";
const DESCRIPTION: &str = "AComics · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
