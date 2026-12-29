//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/ru/nudemoon (Apache-2.0).
const SITE: &str = "https://nude-moon.org";
const ORIGINS: &[&str] = &["https://nude-moon.org"];
const LANGUAGE: &str = "ru";
const NAME: &str = "Nude-Moon";
const ID: &str = "org.omnira.ru.nudemoon";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Nude-Moon · ru manga";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
