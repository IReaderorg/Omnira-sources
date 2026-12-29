//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/webofcomics (Apache-2.0).
const SITE: &str = "https://webofcomics.top";
const ORIGINS: &[&str] = &[
    "https://webofcomics.top",
    "https://img.webofcomics.com",
    "https://imgreserve.webofcomics.com",
    "https://img-reserve2.webofcomics.com",
    "https://transfer.webofcomics.com",
];
const LANGUAGE: &str = "ru";
const NAME: &str = "WebOfComics";
const ID: &str = "org.omnira.ru.webofcomics";
const KIND: &str = "manga";
const DESCRIPTION: &str = "WebOfComics · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
