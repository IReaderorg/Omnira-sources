//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/desu (Apache-2.0).
const SITE: &str = "https://desu.uno";
const ORIGINS: &[&str] = &["https://desu.uno", "https://static.desu.uno"];
const LANGUAGE: &str = "ru";
const NAME: &str = "Desu";
const ID: &str = "org.omnira.ru.desu";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Desu · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
