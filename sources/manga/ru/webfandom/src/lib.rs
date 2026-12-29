//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/webfandom (Apache-2.0).
const SITE: &str = "https://webfandom.ru";
const ORIGINS: &[&str] = &["https://webfandom.ru"];
const LANGUAGE: &str = "ru";
const NAME: &str = "Web Fandom";
const ID: &str = "org.omnira.ru.webfandom";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Web Fandom · ru manga";
const MATURE: bool = false;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
