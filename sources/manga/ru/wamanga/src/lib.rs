//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/wamanga (Apache-2.0).
const SITE: &str = "https://wamanga.ru";
const ORIGINS: &[&str] = &["https://wamanga.ru"];
const LANGUAGE: &str = "ru";
const NAME: &str = "WaManga";
const ID: &str = "org.omnira.ru.wamanga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "WaManga · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;
#[path = "../../../../../templates/mihon_regional/svelte.rs"]
pub mod svelte;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;
mod provider;

omnira_source_sdk::export_extended_source!(reader::Reader);
