//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/mangamen (Apache-2.0).
const SITE: &str = "https://mangamen.com";
const ORIGINS: &[&str] = &["https://mangamen.com"];
const LANGUAGE: &str = "ru";
const NAME: &str = "MangaMen";
const ID: &str = "org.omnira.ru.mangamen";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaMen · ru manga";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
